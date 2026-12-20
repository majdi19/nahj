//! The stack VM. Builtins, operators on non-trivial values, argument matching, patterns, places, type checks and all
//! diagnostics are the tree interpreter's own functions (`Interp::binary_values`, `bind_call_args`, `match_pattern`,
//! `walk`, `coerce`, `x00N`, `stdlib::*`), so behaviour matches.
//!
//! The state (`VmState`) lives in `Interp::vm` for the whole run, so that `Interp::call_closure` can hand a compiled
//! closure back to `call_closure` below (a builtin that takes a function, a constructor...), which runs it on the same
//! stacks (re-entrancy). The loop works on a reference to that state taken through a raw pointer (the box never moves
//! while the program runs) and takes it again after every call that may have re-entered.

use std::cell::RefCell;
use std::rc::Rc;

use unicode_segmentation::UnicodeSegmentation;

use super::op::*;
use crate::ast::{BinOp, Ident};
use crate::diag::Diagnostic;
use crate::interp::place::{LeafOp, Step};
use crate::interp::{field_pos, find_method, missing_label, takes_no_params, CallArg, Ctl, Interp, Var, MAX_DEPTH, R};
use crate::span::Span;
use crate::stdlib;
use crate::value::*;

/// `CallFrame::chunk` of a frame entered from the interpreter side (a builtin calling a closure): its return leaves the loop.
const HOST: u32 = u32::MAX;

struct CallFrame {
    chunk: u32,
    ip: u32,
    base: u32,
}

pub struct VmState {
    prog: Rc<Compiled>,
    stack: Vec<Value>,
    globals: Vec<Option<Value>>,
    frames: Vec<CallFrame>,
    /// call spans of the host frames
    host_spans: Vec<Span>,
    /// argument spans of the calls whose typed prologue is still running
    arg_spans: Vec<Span>,
    /// final value of the receiver / first parameter of the in-out function that just returned
    inout: Option<Value>,
    /// closures of the top-level functions used as values, by chunk
    fn_values: Vec<Option<Value>>,
    /// per Nahj module: its body ran, its module value
    mods: Vec<(bool, Option<Value>)>,
    /// the results of the kept pure recursive functions (`memo.rs`); only with `--تذكر`
    #[cfg(memo)]
    memo: Option<Box<super::memo::Memo>>,
}

fn unset_impl(_: &mut Interp<'_>, _: Args, _: Span) -> Result<Value, Ctl> {
    Ok(Value::Unit)
}

/// Marks a parameter / capture slot that holds no value yet. No program can name it: it never leaves the VM's slots.
pub static UNSET_FN: BuiltinFn = BuiltinFn { name: "%غير_معطى", f: unset_impl };

pub fn unset() -> Value {
    Value::Builtin(&UNSET_FN)
}

#[inline]
pub fn is_unset(v: &Value) -> bool {
    matches!(v, Value::Builtin(b) if std::ptr::eq(*b, &UNSET_FN))
}

/// Runs the compiled program. `keep`: at the end (also after an error) the names of the main program go to the globals of the
/// main frame, as the tree interpreter would have left them (`keep_names`).
pub fn run(it: &mut Interp<'_>, prog: Compiled, keep: bool) -> Result<(), Diagnostic> {
    // the types and enums; taken now because an X001 fills the map with placeholders (`undefined`)
    let types: Vec<(String, Binding)> = if keep {
        it.frame().globals.borrow().iter().map(|(k, b)| (k.clone(), Binding { value: b.value.clone(), mutable: b.mutable })).collect()
    } else {
        Vec::new()
    };
    let prog = Rc::new(prog);
    let mut st = Box::new(VmState {
        stack: Vec::with_capacity(1024),
        globals: vec![None; prog.global_names.len()],
        frames: Vec::new(),
        host_spans: Vec::new(),
        arg_spans: Vec::new(),
        inout: None,
        fn_values: vec![None; prog.chunks.len()],
        mods: vec![(false, None); prog.mod_sites.len()],
        #[cfg(memo)]
        memo: if !keep && prog.memo.iter().any(|m| *m) { Some(Box::default()) } else { None },
        prog: prog.clone(),
    });
    for _ in 0..prog.chunks[0].nlocals {
        st.stack.push(Value::Unit);
    }
    it.vm = Some(st);
    let r = exec(it, 0, 0, 0);
    stdlib::mem::note_end();
    if let (Some(mut st), true) = (it.vm.take(), keep) {
        keep_names(it, &mut st, &prog, types);
    }
    r.map(|_| ())
}

/// A closure of the VM carries its AST, its captures and these globals: once the VM is gone the tree interpreter runs it.
#[cold]
fn keep_names(it: &mut Interp<'_>, st: &mut VmState, prog: &Compiled, types: Vec<(String, Binding)>) {
    let unit = &prog.units[0];
    let mut out = crate::smap::SMap::new();
    for (n, b) in types {
        out.insert(n, b);
    }
    for &g in &unit.globals {
        let name = &prog.global_names[g as usize];
        let value = match st.globals[g as usize].take() {
            Some(v) => v,
            // a top-level function: its chunk comes before any nested function of the same name
            None if unit.fn_names.contains(name) => {
                let is_it = |c: &Chunk| c.unit == 0 && !c.has_recv && c.def.is_some() && c.name == *name;
                match prog.chunks.iter().position(is_it) {
                    Some(f) => fn_value(it, st, prog, f),
                    None => continue,
                }
            }
            None => continue,
        };
        out.insert(name.clone(), Binding { value, mutable: prog.global_mut[g as usize] });
    }
    *it.frame().globals.borrow_mut() = out;
}

/// The running state, through a raw pointer: `it` stays usable next to it. Null when no VM run is active.
fn state(it: &mut Interp<'_>) -> *mut VmState {
    match it.vm.as_deref_mut() {
        Some(s) => s as *mut VmState,
        None => std::ptr::null_mut(),
    }
}

#[cold]
#[inline(never)]
fn internal() -> Diagnostic {
    Diagnostic::error("X000", Span::new(crate::span::FileId(0), 0, 0), "حدث عطل داخل «نهج» نفسه، وهذا ليس خطأ في برنامجك.")
}

fn ctl(c: Ctl) -> Diagnostic {
    match c {
        Ctl::Err(d) => *d,
        Ctl::Ret(_) => internal(),
    }
}

#[inline(never)]
fn build_args(vals: Vec<Value>, names: &[Option<String>]) -> Args {
    let mut a = Args::default();
    for (v, n) in vals.into_iter().zip(names.iter()) {
        match n {
            None => a.pos.push(v),
            Some(n) => a.preps.push((n.clone(), v)),
        }
    }
    a
}

#[inline(never)]
fn call_args(vals: Vec<Value>, names: &[Option<String>], spans: &[Span]) -> Vec<CallArg> {
    vals.into_iter().enumerate().map(|(i, v)| CallArg { name: names[i].clone(), value: v, span: spans[i] }).collect()
}

/// X001 with the same "did you mean" candidates the tree interpreter would see.
#[cold]
#[inline(never)]
fn undefined(it: &mut Interp<'_>, st: &VmState, prog: &Compiled, name: &str, span: Span, assign: bool, chunk: usize) -> Diagnostic {
    let ch = &prog.chunks[chunk];
    let unit = &prog.units[ch.unit as usize];
    {
        let f = it.frames.last_mut().expect("frame");
        let mut map = f.globals.borrow_mut();
        *map = crate::smap::SMap::new();
        for &g in &unit.globals {
            if st.globals[g as usize].is_some() {
                map.insert(prog.global_names[g as usize].clone(), Binding { value: Value::Unit, mutable: true });
            }
        }
        for n in unit.fn_names.iter().chain(unit.const_names.iter()) {
            map.insert(n.clone(), Binding { value: Value::Unit, mutable: false });
        }
        drop(map);
        f.vars = ch.local_names.iter().map(|n| Var { name: n.clone(), value: Value::Unit, mutable: true }).collect();
    }
    it.x001(name, span, assign)
}

#[cold]
#[inline(never)]
fn raise(it: &mut Interp<'_>, st: &VmState, prog: &Compiled, i: u32, chunk: usize) -> Diagnostic {
    match &prog.fails[i as usize] {
        Fail::Immut { name, span, method, mutate, recv } => {
            if *recv {
                it.x014(*span, name, method.as_deref(), true)
            } else if *mutate {
                it.x014(*span, name, method.as_deref(), false)
            } else {
                it.x007(*span, name)
            }
        }
        Fail::Outer { name, span } => it.x007_outer(name, *span),
        Fail::BreakOutside { span, kw } => it.x019_loop(*span, kw),
        Fail::ReturnOutside { span } => it.x019_return(*span),
        Fail::Undefined { name, span, assign } => undefined(it, st, prog, name, *span, *assign, chunk),
        Fail::Target { span } => it.x007_target(*span),
        Fail::NotPlace { span, fname } => it.x014_not_place(*span, fname),
    }
}

/// The two lookups `py_explicit` makes, answered from the VM's slots.
#[inline(never)]
fn py_lookups(st: &VmState, site: &PySite, base: usize) -> (bool, bool) {
    let head = match site.head_known {
        Known::Yes | Known::Local(_) => true,
        Known::No => false,
        Known::Global(g, alt) => alt || st.globals[g as usize].is_some(),
    };
    let free = match site.m_free {
        Known::Yes => true,
        Known::No => false,
        Known::Global(g, alt) => match &st.globals[g as usize] {
            Some(v) => matches!(v, Value::Module(_)),
            None => alt,
        },
        Known::Local(s) => matches!(st.stack[base + s as usize], Value::Module(_)),
    };
    (head, free)
}

/// The span of the call that entered the running function.
fn call_span(st: &VmState, prog: &Compiled) -> Span {
    match st.frames.last() {
        Some(fr) if fr.chunk != HOST => prog.chunks[fr.chunk as usize].spans[fr.ip as usize - 1],
        _ => st.host_spans.last().copied().unwrap_or_else(|| Span::new(crate::span::FileId(0), 0, 0)),
    }
}

#[inline(never)]
fn fn_value(it: &Interp<'_>, st: &mut VmState, prog: &Compiled, f: usize) -> Value {
    if let Some(v) = &st.fn_values[f] {
        return v.clone();
    }
    let ch = &prog.chunks[f];
    let v = Value::Func(Rc::new(Closure {
        name: ch.name.clone(),
        recv: None,
        kind: ClosureKind::Def(ch.def.clone().expect("function chunk")),
        captures: RefCell::new(Rc::new(Vec::new())),
        globals: it.frame().globals.clone(),
        vm_chunk: f as u32,
    }));
    st.fn_values[f] = Some(v.clone());
    v
}

#[inline(never)]
fn capture(st: &VmState, site: &ClosureSite, base: usize) -> Vec<Var> {
    site.caps
        .iter()
        .map(|c| Var {
            name: c.name.clone(),
            mutable: false,
            value: match c.src {
                CapSrc::Local(s) => st.stack[base + s as usize].clone(),
                // the tree interpreter freezes a mutable global a lambda uses, unless it holds a function
                CapSrc::GlobalIfSet(g) => match &st.globals[g as usize] {
                    Some(v) if !matches!(v, Value::Func(_)) => v.clone(),
                    _ => unset(),
                },
                CapSrc::Unset => unset(),
            },
        })
        .collect()
}

/// Pushes the receiver and the arguments of a call matched to the parameters of chunk `f` (not the captures).
#[inline(never)]
fn push_args(it: &mut Interp<'_>, st: &mut VmState, prog: &Compiled, f: usize, this: Option<Value>, args: Vec<CallArg>, span: Span) -> Result<(), Diagnostic> {
    let ch = &prog.chunks[f];
    let ps = &ch.params;
    let slots = match it.bind_call_args(&ch.name, ps.len(), &|i| (ps[i].prep.as_deref(), ps[i].name.as_str()), args, span) {
        Ok(s) => s,
        Err(c) => return Err(ctl(c)),
    };
    let (mark, smark) = (st.stack.len(), st.arg_spans.len());
    if let Some(t) = this {
        st.stack.push(t);
    }
    for (p, slot) in ps.iter().zip(slots) {
        match slot {
            Some((v, sp)) => {
                st.stack.push(v);
                if ch.typed {
                    st.arg_spans.push(sp);
                }
            }
            None => {
                if let Some(l) = &p.lit {
                    st.stack.push(l.clone());
                } else if p.has_default || p.deferred {
                    st.stack.push(unset());
                } else {
                    st.stack.truncate(mark);
                    st.arg_spans.truncate(smark);
                    let names = ps.iter().map(|p| p.name.as_str()).collect();
                    return Err(it.x008_missing(span, &ch.name, &missing_label(p.prep.as_deref(), &p.name), names));
                }
                if ch.typed {
                    st.arg_spans.push(p.default_span);
                }
            }
        }
    }
    Ok(())
}

enum RecvAct {
    /// no field or method of that name: the normal call
    Normal,
    /// a field: its value replaced the arguments
    Done,
    /// a method (or a parameterless function of a module): its arguments are in place, enter this chunk
    Enter(usize),
    /// a `عدّل` method: continue at the write-back block
    Mut(u32),
}

/// Replaces the arguments of `f x ...` on the stack by the receiver and the arguments of method chunk `f`.
#[inline(never)]
fn method_args(it: &mut Interp<'_>, st: &mut VmState, prog: &Compiled, site: &RecvSite, f: usize, recv: Value) -> Result<(), Diagnostic> {
    if f == 0 {
        return Err(internal());
    }
    let n = st.stack.len() - site.nargs as usize;
    let mut vals = st.stack.split_off(n);
    let pi = vals.len() - 1 - site.from_top as usize;
    vals.remove(pi);
    let (mut names, mut spans) = (site.names.clone(), site.arg_spans.clone());
    names.remove(pi);
    spans.remove(pi);
    push_args(it, st, prog, f, Some(recv), call_args(vals, &names, &spans), site.span)
}

#[allow(clippy::too_many_arguments)]
fn enter_method(it: &mut Interp<'_>, st: &mut VmState, prog: &Compiled, site: &RecvSite, cur: usize, recv: Value, closure: Rc<Closure>, mutating: bool) -> Result<RecvAct, Diagnostic> {
    if mutating {
        // `عدّل` method: the receiver must be a place; the new value is written back
        return match site.mutp {
            MutRecv::NotPlace(sp) => Err(it.x014_not_place(sp, &site.head)),
            MutRecv::Fail(f) => Err(raise(it, st, prog, f, cur)),
            MutRecv::At(entry) => Ok(RecvAct::Mut(entry)),
        };
    }
    let f = closure.vm_chunk as usize;
    method_args(it, st, prog, site, f, recv)?;
    Ok(RecvAct::Enter(f))
}

/// `Recv` on a struct / variant / module receiver (`dispatch_on_receiver` of the tree interpreter).
#[inline(never)]
fn recv_slow(it: &mut Interp<'_>, st: &mut VmState, prog: &Compiled, site: &RecvSite, cur: usize) -> Result<RecvAct, Diagnostic> {
    let idx = st.stack.len() - 1 - site.from_top as usize;
    let recv = st.stack[idx].clone();
    let n = st.stack.len() - site.nargs as usize;
    Ok(match &recv {
        Value::Struct(sv) => {
            if let Some(i) = field_pos(&sv.ty.fields, &site.head) {
                st.stack.truncate(n);
                st.stack.push(sv.fields[i].clone());
                return Ok(RecvAct::Done);
            }
            let Some(m) = find_method(&sv.ty, &site.head) else { return Ok(RecvAct::Normal) };
            let (closure, mutating) = (m.closure.clone(), m.mutating);
            enter_method(it, st, prog, site, cur, recv.clone(), closure, mutating)?
        }
        Value::Enum(ev) => match field_pos(&ev.info.variants[ev.idx].fields, &site.head) {
            Some(i) => {
                st.stack.truncate(n);
                st.stack.push(ev.payload[i].clone());
                RecvAct::Done
            }
            None => match it.method_of(&recv, &site.head) {
                Some((closure, mutating)) => enter_method(it, st, prog, site, cur, recv.clone(), closure, mutating)?,
                None => RecvAct::Normal,
            },
        },
        Value::Module(m) => match m.get(&site.head) {
            Some(Value::Func(c)) if takes_no_params(&c) => {
                // every function value of a VM run is a compiled closure
                if c.vm_chunk == 0 {
                    return Err(internal());
                }
                st.stack.truncate(n);
                for v in c.captures.borrow().iter() {
                    st.stack.push(v.value.clone());
                }
                RecvAct::Enter(c.vm_chunk as usize)
            }
            Some(Value::Builtin(b)) if crate::stdlib::terminal::is_nullary(b) => {
                let v = (b.f)(it, crate::value::Args::default(), site.span).map_err(ctl)?;
                st.stack.truncate(n);
                st.stack.push(v);
                RecvAct::Done
            }
            Some(v) if !matches!(v, Value::Builtin(_) | Value::Func(_)) => {
                st.stack.truncate(n);
                st.stack.push(v);
                RecvAct::Done
            }
            _ => RecvAct::Normal,
        },
        _ => RecvAct::Normal,
    })
}

/// The callee of `CallConst` / of a `CallValue` that is not a compiled closure.
#[inline(never)]
fn call_const(it: &mut Interp<'_>, callee: &Value, vals: Vec<Value>, site: &CallSite) -> R<Value> {
    match callee {
        Value::Builtin(b) => (b.f)(it, build_args(vals, &site.names), site.span),
        Value::TypeCtor(_) | Value::EnumCtor(..) | Value::Func(_) => {
            it.call_value(callee, call_args(vals, &site.names, &site.arg_spans), site.span, site.callee_span)
        }
        Value::Module(m) if !vals.is_empty() && m.own_callable().is_some() => {
            let g = m.own_callable().unwrap_or(Value::Unit);
            call_const(it, &g, vals, site)
        }
        other => {
            if vals.is_empty() {
                Ok(other.clone())
            } else {
                Err(it.x009(site.callee_span, other).into())
            }
        }
    }
}

#[inline(never)]
fn make_path(site: &PlaceSite, idx: Vec<Value>) -> Vec<Step> {
    let mut idx = idx.into_iter();
    site.steps
        .iter()
        .map(|s| match s {
            StepT::Field(n, sp) => Step::Field(n.clone(), *sp),
            StepT::Index(sp) => Step::Index(idx.next().unwrap_or(Value::Unit), *sp),
        })
        .collect()
}

fn take_root(st: &mut VmState, r: PlaceRef, base: usize) -> Option<Value> {
    match r {
        PlaceRef::Local(i) => Some(std::mem::replace(&mut st.stack[base + i as usize], Value::Unit)),
        PlaceRef::Global(g) => st.globals[g as usize].as_mut().map(|v| std::mem::replace(v, Value::Unit)),
    }
}

fn put_root(st: &mut VmState, r: PlaceRef, base: usize, v: Value) {
    match r {
        PlaceRef::Local(i) => st.stack[base + i as usize] = v,
        PlaceRef::Global(g) => st.globals[g as usize] = Some(v),
    }
}

/// Assignment to a place (the tree interpreter's `assign_place`).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn place_set(it: &mut Interp<'_>, st: &mut VmState, prog: &Compiled, site: &PlaceSite, path: Vec<Step>, v: Value, base: usize, cur: usize) -> Result<(), Diagnostic> {
    let r = match site.write {
        Ok(r) => r,
        Err(f) => return Err(raise(it, st, prog, f, cur)),
    };
    let Some(mut root) = take_root(st, r, base) else {
        return Err(undefined(it, st, prog, &site.root_name, site.root_span, true, cur));
    };
    if path.is_empty() {
        put_root(st, r, base, v);
        return Ok(());
    }
    // `Set` only checks the type of a typed field: no user code runs
    let res = it.walk(&mut root, &path, LeafOp::Set(v), site.span);
    put_root(st, r, base, root);
    res.map(|_| ()).map_err(ctl)
}

/// What `call_closure` refuses before running anything (depth, memory), for a built-in that skips a call it would have made.
#[cfg(live)]
pub fn check_call(it: &mut Interp<'_>, span: Span) -> R<()> {
    it.check_stack(span)?;
    let p = state(it);
    // SAFETY: as in `call_closure`: the state is boxed in `it.vm` and nothing else holds a reference to it now
    if !p.is_null() && unsafe { &*p }.frames.len() + 1 >= MAX_DEPTH {
        return Err(it.x015(span).into());
    }
    Ok(())
}

/// Runs a compiled closure for the interpreter side (`Interp::call_closure`): a builtin such as `طبّق` calling a
/// function the VM made. Returns the result and, for an in-out function, the final value of its first parameter.
pub fn call_closure(it: &mut Interp<'_>, c: &Rc<Closure>, this: Option<(Value, bool)>, args: Vec<CallArg>, span: Span) -> R<(Value, Option<Value>)> {
    it.check_stack(span)?;
    let p = state(it);
    if p.is_null() {
        return Err(internal().into());
    }
    // SAFETY: the state is boxed in `it.vm` for the whole run and nothing else holds a reference to it now: the loop
    // that called into the interpreter takes its own reference again when this returns (`host!`)
    let st: &mut VmState = unsafe { &mut *p };
    let prog_rc = st.prog.clone();
    let prog: &Compiled = &prog_rc;
    let f = c.vm_chunk as usize;
    if f >= prog.chunks.len() {
        return Err(internal().into());
    }
    if st.frames.len() + 1 >= MAX_DEPTH {
        return Err(it.x015(span).into());
    }
    stdlib::mem::reserve(0, span)?;
    let (m_stack, m_frames, m_spans, m_host) = (st.stack.len(), st.frames.len(), st.arg_spans.len(), st.host_spans.len());
    if let Err(d) = push_args(it, st, prog, f, this.map(|t| t.0), args, span) {
        return Err(d.into());
    }
    for v in c.captures.borrow().iter() {
        st.stack.push(v.value.clone());
    }
    let callee = &prog.chunks[f];
    st.frames.push(CallFrame { chunk: HOST, ip: 0, base: 0 });
    st.host_spans.push(span);
    let base = st.stack.len() - callee.nparams;
    for _ in callee.nparams..callee.nlocals {
        st.stack.push(Value::Unit);
    }
    let r = exec(it, f, 0, base);
    let p = state(it);
    if p.is_null() {
        return Err(internal().into());
    }
    // SAFETY: as above; the nested loop has returned
    let st: &mut VmState = unsafe { &mut *p };
    st.host_spans.truncate(m_host);
    match r {
        Ok(v) => {
            let inout = if callee.inout { st.inout.take() } else { None };
            Ok((v, inout))
        }
        Err(d) => {
            st.stack.truncate(m_stack);
            st.frames.truncate(m_frames);
            st.arg_spans.truncate(m_spans);
            Err(d.into())
        }
    }
}

fn exec<'a>(it: &mut Interp<'a>, mut cur: usize, mut ip: usize, mut base: usize) -> Result<Value, Diagnostic> {
    let p = state(it);
    if p.is_null() {
        return Err(internal());
    }
    // SAFETY: the state is boxed in `it.vm` for the whole run (the box does not move); this reference is the only one
    // in use while the loop runs, and it is taken again after every call that may re-enter (`host!`)
    let mut st: &mut VmState = unsafe { &mut *p };
    let prog_rc = st.prog.clone();
    let prog: &Compiled = &prog_rc;
    let mut code: &[Op] = &prog.chunks[cur].code;

    macro_rules! fail {
        ($e:expr) => {{
            return Err($e);
        }};
    }
    macro_rules! tri {
        ($e:expr) => {
            match $e {
                Ok(v) => v,
                Err(c) => fail!(ctl(c)),
            }
        };
    }
    // a call into the interpreter that may call a compiled closure back (`call_closure`): our reference to the state
    // is not used across it and is taken again afterwards
    macro_rules! host {
        ($e:expr) => {{
            let r = $e;
            let p = state(it);
            if p.is_null() {
                return Err(internal());
            }
            // SAFETY: see the top of this function
            st = unsafe { &mut *p };
            r
        }};
    }
    macro_rules! pop {
        () => {
            st.stack.pop().expect("stack")
        };
    }
    macro_rules! span {
        () => {
            prog.chunks[cur].spans[ip - 1]
        };
    }
    macro_rules! push_frame {
        ($f:expr) => {{
            let f = $f as usize;
            if st.frames.len() + 1 >= MAX_DEPTH {
                fail!(it.x015(span!()));
            }
            if stdlib::mem::limited() {
                    tri!(stdlib::mem::reserve(0, span!()));
                }
            let callee = &prog.chunks[f];
            st.frames.push(CallFrame { chunk: cur as u32, ip: ip as u32, base: base as u32 });
            base = st.stack.len() - callee.nparams;
            for _ in callee.nparams..callee.nlocals {
                st.stack.push(Value::Unit);
            }
            cur = f;
            code = &callee.code;
            ip = 0;
        }};
    }
    macro_rules! ret {
        ($v:expr) => {{
            let v = $v;
            st.stack.truncate(base);
            let fr = st.frames.pop().expect("frame");
            if fr.chunk == HOST {
                return Ok(v);
            }
            st.stack.push(v);
            cur = fr.chunk as usize;
            code = &prog.chunks[cur].code;
            ip = fr.ip as usize;
            base = fr.base as usize;
        }};
    }
    macro_rules! bin {
        ($op:expr, $site:expr, $fast:expr) => {{
            let b = pop!();
            let a = pop!();
            let fast: Option<Value> = $fast(&a, &b);
            match fast {
                Some(v) => st.stack.push(v),
                None => {
                    let [s, ls, rs] = prog.bin_sites[$site as usize];
                    match it.binary_values($op, &a, &b, s, ls, rs) {
                        Ok(v) => st.stack.push(v),
                        Err(c) => fail!(ctl(c)),
                    }
                }
            }
        }};
    }

    loop {
        let op = code[ip];
        ip += 1;
        match op {
            Op::Const(i) => st.stack.push(prog.consts[i as usize].clone()),
            Op::PushInt(i) => st.stack.push(Value::Int(i as i64)),
            Op::PushTrue => st.stack.push(Value::Bool(true)),
            Op::PushFalse => st.stack.push(Value::Bool(false)),
            Op::Pop => {
                st.stack.pop();
            }
            Op::Swap => {
                let n = st.stack.len();
                st.stack.swap(n - 1, n - 2);
            }
            Op::LoadLocal(s) => {
                let v = st.stack[base + s as usize].clone();
                st.stack.push(v);
            }
            Op::StoreLocal(s) => {
                let v = pop!();
                st.stack[base + s as usize] = v;
            }
            #[cfg(moves)]
            Op::TakeLocal(s) => {
                let v = std::mem::replace(&mut st.stack[base + s as usize], Value::Unit);
                st.stack.push(v);
            }
            #[cfg(moves)]
            Op::TakeGlobal(g) => match &mut st.globals[g as usize] {
                Some(v) => {
                    let v = std::mem::replace(v, Value::Unit);
                    st.stack.push(v);
                }
                None => {
                    let sp = span!();
                    fail!(undefined(it, &st, prog, &prog.global_names[g as usize], sp, false, cur));
                }
            },
            Op::CopyLocal { src, dst } => {
                let v = st.stack[base + src as usize].clone();
                st.stack[base + dst as usize] = v;
            }
            Op::LoadGlobal(g) => match &st.globals[g as usize] {
                Some(v) => {
                    let v = v.clone();
                    st.stack.push(v);
                }
                None => {
                    let sp = span!();
                    fail!(undefined(it, &st, prog, &prog.global_names[g as usize], sp, false, cur));
                }
            },
            Op::StoreGlobal(g) => {
                let v = pop!();
                st.globals[g as usize] = Some(v);
            }
            Op::AssignGlobal(g) => {
                let v = pop!();
                match &mut st.globals[g as usize] {
                    Some(slot) => *slot = v,
                    None => {
                        let sp = span!();
                        fail!(undefined(it, &st, prog, &prog.global_names[g as usize], sp, true, cur));
                    }
                }
            }
            Op::LoadGlobalOr(a) => {
                let (g, c) = prog.alts[a as usize];
                let v = match &st.globals[g as usize] {
                    Some(v) => v.clone(),
                    None => prog.consts[c as usize].clone(),
                };
                st.stack.push(v);
            }
            Op::LoadFrozen { slot, skip } => {
                let v = &st.stack[base + slot as usize];
                if !is_unset(v) {
                    let v = v.clone();
                    st.stack.push(v);
                    ip = skip as usize;
                }
            }
            Op::Add(s) => bin!(BinOp::Add, s, |a: &Value, b: &Value| match (a, b) {
                (Value::Int(x), Value::Int(y)) => x.checked_add(*y).map(Value::Int),
                (Value::Float(x), Value::Float(y)) => Some(Value::Float(x + y)),
                _ => None,
            }),
            Op::Sub(s) => bin!(BinOp::Sub, s, |a: &Value, b: &Value| match (a, b) {
                (Value::Int(x), Value::Int(y)) => x.checked_sub(*y).map(Value::Int),
                (Value::Float(x), Value::Float(y)) => Some(Value::Float(x - y)),
                _ => None,
            }),
            Op::Mul(s) => bin!(BinOp::Mul, s, |a: &Value, b: &Value| match (a, b) {
                (Value::Int(x), Value::Int(y)) => x.checked_mul(*y).map(Value::Int),
                (Value::Float(x), Value::Float(y)) => Some(Value::Float(x * y)),
                _ => None,
            }),
            Op::Div(s) => bin!(BinOp::Div, s, |_: &Value, _: &Value| None),
            Op::IntDiv(s) => bin!(BinOp::IntDiv, s, |a: &Value, b: &Value| match (a, b) {
                (Value::Int(x), Value::Int(y)) if *y > 0 => Some(Value::Int(x.div_euclid(*y))),
                _ => None,
            }),
            Op::Mod(s) => bin!(BinOp::Mod, s, |a: &Value, b: &Value| match (a, b) {
                (Value::Int(x), Value::Int(y)) if *y > 0 => Some(Value::Int(x.rem_euclid(*y))),
                _ => None,
            }),
            Op::Pow(s) => bin!(BinOp::Pow, s, |_: &Value, _: &Value| None),
            Op::Eq(s) => bin!(BinOp::Eq, s, |a: &Value, b: &Value| match (a, b) {
                (Value::Int(x), Value::Int(y)) => Some(Value::Bool(x == y)),
                _ => None,
            }),
            Op::NotEq(s) => bin!(BinOp::NotEq, s, |a: &Value, b: &Value| match (a, b) {
                (Value::Int(x), Value::Int(y)) => Some(Value::Bool(x != y)),
                _ => None,
            }),
            Op::Lt(s) => bin!(BinOp::Lt, s, |a: &Value, b: &Value| match (a, b) {
                (Value::Int(x), Value::Int(y)) => Some(Value::Bool(x < y)),
                (Value::Float(x), Value::Float(y)) => Some(Value::Bool(x < y)),
                _ => None,
            }),
            Op::LtEq(s) => bin!(BinOp::LtEq, s, |a: &Value, b: &Value| match (a, b) {
                (Value::Int(x), Value::Int(y)) => Some(Value::Bool(x <= y)),
                (Value::Float(x), Value::Float(y)) => Some(Value::Bool(x <= y)),
                _ => None,
            }),
            Op::Gt(s) => bin!(BinOp::Gt, s, |a: &Value, b: &Value| match (a, b) {
                (Value::Int(x), Value::Int(y)) => Some(Value::Bool(x > y)),
                (Value::Float(x), Value::Float(y)) => Some(Value::Bool(x > y)),
                _ => None,
            }),
            Op::GtEq(s) => bin!(BinOp::GtEq, s, |a: &Value, b: &Value| match (a, b) {
                (Value::Int(x), Value::Int(y)) => Some(Value::Bool(x >= y)),
                (Value::Float(x), Value::Float(y)) => Some(Value::Bool(x >= y)),
                _ => None,
            }),
            Op::In(s) => bin!(BinOp::In, s, |_: &Value, _: &Value| None),
            Op::AddLocal { slot, site } => {
                let b = pop!();
                match (&mut st.stack[base + slot as usize], &b) {
                    (Value::Int(x), Value::Int(y)) => {
                        if let Some(r) = x.checked_add(*y) {
                            *x = r;
                            continue;
                        }
                    }
                    (Value::Float(x), Value::Float(y)) => {
                        *x += *y;
                        continue;
                    }
                    (Value::Str(t), Value::Str(u)) => {
                        t.push_str(u);
                        continue;
                    }
                    #[cfg(moves)]
                    // not under a limit: in place keeps the larger capacity, which the limit counts
                    (Value::List(l), Value::List(m)) if !stdlib::mem::limited() => {
                        if let Some(l) = Rc::get_mut(l) {
                            m.iter().for_each(|x| l.push(x.clone()));
                            continue;
                        }
                    }
                    _ => {}
                }
                let [s, ls, rs] = prog.bin_sites[site as usize];
                let old = st.stack[base + slot as usize].clone();
                let v = tri!(it.binary_values(BinOp::Add, &old, &b, s, ls, rs));
                st.stack[base + slot as usize] = v;
            }
            Op::AddGlobal(a) => {
                let (g, [s, ls, rs]) = prog.add_sites[a as usize];
                let b = pop!();
                let Some(slot) = st.globals[g as usize].as_mut() else {
                    fail!(undefined(it, &st, prog, &prog.global_names[g as usize], ls, false, cur));
                };
                match (&mut *slot, &b) {
                    (Value::Int(x), Value::Int(y)) => {
                        if let Some(r) = x.checked_add(*y) {
                            *x = r;
                            continue;
                        }
                    }
                    (Value::Float(x), Value::Float(y)) => {
                        *x += *y;
                        continue;
                    }
                    (Value::Str(t), Value::Str(u)) => {
                        t.push_str(u);
                        continue;
                    }
                    #[cfg(moves)]
                    // not under a limit: in place keeps the larger capacity, which the limit counts
                    (Value::List(l), Value::List(m)) if !stdlib::mem::limited() => {
                        if let Some(l) = Rc::get_mut(l) {
                            m.iter().for_each(|x| l.push(x.clone()));
                            continue;
                        }
                    }
                    _ => {}
                }
                let old = slot.clone();
                let v = tri!(it.binary_values(BinOp::Add, &old, &b, s, ls, rs));
                st.globals[g as usize] = Some(v);
            }
            Op::Neg => {
                let v = pop!();
                match v {
                    Value::Int(i) => match i.checked_neg() {
                        Some(n) => st.stack.push(Value::Int(n)),
                        // the same general path as the tree interpreter: -(-2^63) is a big integer
                        None => match crate::num::neg(&Value::Int(i)) {
                            Ok(v) => st.stack.push(v),
                            Err(e) => fail!(ctl(it.num_err(e, span!()))),
                        },
                    },
                    Value::Big(_) => match crate::num::neg(&v) {
                        Ok(r) => st.stack.push(r),
                        Err(e) => fail!(ctl(it.num_err(e, span!()))),
                    },
                    Value::Float(f) => st.stack.push(Value::Float(-f)),
                    other => fail!(it.x002_unary(span!(), &other)),
                }
            }
            Op::Not => {
                let v = pop!();
                match v.truth() {
                    Some(b) => st.stack.push(Value::Bool(!b)),
                    None => fail!(it.x018(span!(), &v)),
                }
            }
            // on the hot path: these run once every round of a loop that declares a variable
            Op::Clear { from, n: 1 } => st.stack[base + from as usize] = Value::Unit,
            Op::Clear { from, n } => {
                let at = base + from as usize;
                st.stack[at..at + n as usize].iter_mut().for_each(|v| *v = Value::Unit);
            }
            Op::ClearJump { slot, to } => {
                st.stack[base + slot as usize] = Value::Unit;
                if (to as usize) < ip && stdlib::mem::limited() {
                    tri!(stdlib::mem::reserve(0, span!()));
                }
                ip = to as usize
            }
            Op::Jump(t) => {
                // a backward jump is the safe point of a `طالما` loop
                if (t as usize) < ip {
                    if stdlib::mem::limited() {
                    tri!(stdlib::mem::reserve(0, span!()));
                }
                }
                ip = t as usize
            }
            // 1 and 0 stand for `صح` / `خطأ` here (`Value::truth`)
            Op::JumpIfFalse(t) => match pop!() {
                Value::Bool(true) | Value::Int(1) => {}
                Value::Bool(false) | Value::Int(0) => ip = t as usize,
                other => fail!(it.x018(span!(), &other)),
            },
            Op::AndJump(t) => match pop!() {
                Value::Bool(true) | Value::Int(1) => {}
                Value::Bool(false) | Value::Int(0) => {
                    st.stack.push(Value::Bool(false));
                    ip = t as usize;
                }
                other => fail!(it.x018(span!(), &other)),
            },
            Op::OrJump(t) => match pop!() {
                Value::Bool(false) | Value::Int(0) => {}
                Value::Bool(true) | Value::Int(1) => {
                    st.stack.push(Value::Bool(true));
                    ip = t as usize;
                }
                other => fail!(it.x018(span!(), &other)),
            },
            // the result of `و` / `أو` is always a boolean value
            Op::AssertBool => match st.stack.last().and_then(Value::truth) {
                Some(b) => {
                    if let Some(top) = st.stack.last_mut() {
                        *top = Value::Bool(b);
                    }
                }
                None => {
                    let v = pop!();
                    fail!(it.x018(span!(), &v));
                }
            },
            Op::RangeSetup { h, exit, down } => {
                let (Value::Int(s), Value::Int(e)) = (&st.stack[base + h as usize], &st.stack[base + h as usize + 1]) else {
                    unreachable!()
                };
                let (s, e) = (*s, *e);
                // `من أ إلى ب` is empty when a > b; `من أ نزولا إلى ب` is empty when a < b
                if (!down && s > e) || (down && s < e) {
                    ip = exit as usize;
                } else {
                    st.stack[base + h as usize + 2] = Value::Int(if down { -1 } else { 1 });
                }
            }
            Op::RangeNext { h, exit } => {
                if stdlib::mem::limited() {
                    tri!(stdlib::mem::reserve(0, span!()));
                }
                let h = base + h as usize;
                let (Value::Int(cur_v), Value::Int(end), Value::Int(step)) = (&st.stack[h], &st.stack[h + 1], &st.stack[h + 2]) else {
                    unreachable!()
                };
                let (cv, end, step) = (*cur_v, *end, *step);
                if step == 0 {
                    ip = exit as usize;
                } else {
                    st.stack.push(Value::Int(cv));
                    if cv == end {
                        st.stack[h + 2] = Value::Int(0);
                    } else {
                        st.stack[h] = Value::Int(cv + step);
                    }
                }
            }
            Op::IterNext { h, exit } => {
                if stdlib::mem::limited() {
                    tri!(stdlib::mem::reserve(0, span!()));
                }
                let h = base + h as usize;
                let i = match &st.stack[h + 1] {
                    Value::Int(i) => *i as usize,
                    _ => unreachable!(),
                };
                let item = match &st.stack[h] {
                    Value::List(l) => l.get(i).cloned(),
                    _ => unreachable!(),
                };
                match item {
                    Some(v) => {
                        st.stack[h + 1] = Value::Int(i as i64 + 1);
                        st.stack.push(v);
                    }
                    None => ip = exit as usize,
                }
            }
            Op::Call(f) => {
                if st.frames.len() + 1 >= MAX_DEPTH {
                    fail!(it.x015(span!()));
                }
                if stdlib::mem::limited() {
                    tri!(stdlib::mem::reserve(0, span!()));
                }
                let callee = &prog.chunks[f as usize];
                st.frames.push(CallFrame { chunk: cur as u32, ip: ip as u32, base: base as u32 });
                base = st.stack.len() - callee.nparams;
                for _ in callee.nparams..callee.nlocals {
                    st.stack.push(Value::Unit);
                }
                cur = f as usize;
                code = &callee.code;
                ip = 0;
            }
            Op::Ret => {
                let v = pop!();
                ret!(v);
            }
            // a call of a kept function (`memo.rs`): an answer for these arguments is no call; the same call otherwise
            #[cfg(memo)]
            Op::CallMemo(f) => {
                if st.frames.len() + 1 >= MAX_DEPTH {
                    fail!(it.x015(span!()));
                }
                let mut hit = None;
                if let Some(m) = st.memo.as_deref_mut() {
                    let at = st.stack.len() - prog.chunks[f as usize].nparams;
                    if let super::memo::Enter::Hit(v) = m.enter(f, &st.stack[at..], st.frames.len() + 1) {
                        hit = Some((at, v));
                    }
                }
                match hit {
                    Some((at, v)) => {
                        st.stack.truncate(at);
                        st.stack.push(v);
                    }
                    None => push_frame!(f),
                }
            }
            #[cfg(memo)]
            Op::RetMemo => {
                let v = pop!();
                if let Some(m) = st.memo.as_deref_mut() {
                    m.leave(cur, st.frames.len(), &v);
                }
                ret!(v);
            }
            Op::RetUnit => ret!(Value::Unit),
            Op::RetInout => {
                let v = pop!();
                st.inout = Some(st.stack[base].clone());
                ret!(v);
            }
            Op::Halt => return Ok(Value::Unit),
            Op::Recv(s) => {
                let site = &prog.recv_sites[s as usize];
                let idx = st.stack.len() - 1 - site.from_top as usize;
                if !matches!(st.stack[idx], Value::Struct(_) | Value::Enum(_) | Value::Module(_)) {
                    ip = site.normal as usize;
                    continue;
                }
                match recv_slow(it, &mut st, prog, site, cur) {
                    Ok(RecvAct::Normal) => ip = site.normal as usize,
                    Ok(RecvAct::Done) => {}
                    Ok(RecvAct::Mut(entry)) => ip = entry as usize,
                    Ok(RecvAct::Enter(f)) => push_frame!(f),
                    Err(d) => fail!(d),
                }
            }
            Op::RecvMut(s) => {
                let site = &prog.recv_sites[s as usize];
                let idx = st.stack.len() - 1 - site.from_top as usize;
                let recv = st.stack[idx].clone();
                let f = match &recv {
                    _ => it.method_of(&recv, &site.head).map_or(0, |m| m.0.vm_chunk as usize),
                };
                if let Err(d) = method_args(it, &mut st, prog, site, f, recv) {
                    fail!(d);
                }
                push_frame!(f);
            }
            Op::CallSlow(s) => {
                let site = &prog.call_sites[s as usize];
                let start = st.stack.len() - site.names.len();
                let vals = st.stack.split_off(start);
                if let Err(d) = push_args(it, &mut st, prog, site.chunk as usize, None, call_args(vals, &site.names, &site.arg_spans), site.span) {
                    fail!(d);
                }
                push_frame!(site.chunk);
            }
            Op::CallValue(s) => {
                let site = &prog.call_sites[s as usize];
                let n = site.names.len();
                let callee = if site.callee_first {
                    let at = st.stack.len() - n - 1;
                    st.stack.remove(at)
                } else {
                    pop!()
                };
                match &callee {
                    Value::Func(c) if c.vm_chunk != 0 => {
                        let f = c.vm_chunk as usize;
                        let ch = &prog.chunks[f];
                        if !(ch.simple && n == ch.params.len() && site.names.iter().all(|x| x.is_none())) {
                            let start = st.stack.len() - n;
                            let vals = st.stack.split_off(start);
                            if let Err(d) = push_args(it, &mut st, prog, f, None, call_args(vals, &site.names, &site.arg_spans), site.span) {
                                fail!(d);
                            }
                        }
                        for v in c.captures.borrow().iter() {
                            st.stack.push(v.value.clone());
                        }
                        push_frame!(f);
                    }
                    other => {
                        let start = st.stack.len() - n;
                        let vals = st.stack.split_off(start);
                        let r = host!(call_const(it, other, vals, site));
                        st.stack.push(tri!(r));
                    }
                }
            }
            Op::CallConst(s) => {
                let site = &prog.call_sites[s as usize];
                let start = st.stack.len() - site.names.len();
                let vals = st.stack.split_off(start);
                let r = host!(call_const(it, &site.callee, vals, site));
                st.stack.push(tri!(r));
            }
            Op::MutCall(s) => {
                let site = &prog.mut_sites[s as usize];
                let MutKind::Var(place) = site.place else { unreachable!() };
                if site.append {
                    let v = pop!();
                    let slot = match place {
                        PlaceRef::Local(i) => Some(&mut st.stack[base + i as usize]),
                        PlaceRef::Global(g) => st.globals[g as usize].as_mut(),
                    };
                    // a shared list takes the general path (the copy is pre-checked there)
                    if let Some(Value::List(rc)) = slot {
                        if let Some(xs) = Rc::get_mut(rc) {
                            xs.push(v);
                            st.stack.push(Value::Unit);
                            continue;
                        }
                    }
                    st.stack.push(v);
                }
                let n = site.names.len();
                let start = st.stack.len() - n;
                let vals = st.stack.split_off(start);
                let a = build_args(vals, &site.names);
                let Some(mut leaf) = take_root(&mut st, place, base) else {
                    // the tree interpreter evaluates the place as a value first: X001 of a read
                    let PlaceRef::Global(g) = place else { unreachable!() };
                    fail!(undefined(it, &st, prog, &prog.global_names[g as usize], site.root_span, false, cur));
                };
                let (name, sp) = (site.builtin.name, site.span);
                let r = host!(stdlib::apply_mutating(it, name, &mut leaf, a, sp));
                put_root(&mut st, place, base, leaf);
                st.stack.push(tri!(r));
            }
            Op::ParamDefault { slot, skip } => {
                if !is_unset(&st.stack[base + slot as usize]) {
                    ip = skip as usize;
                }
            }
            Op::ParamsDone(n) => {
                let l = st.arg_spans.len() - n as usize;
                st.arg_spans.truncate(l);
            }
            Op::MakeList(n) => {
                let start = st.stack.len() - n as usize;
                let items = st.stack.split_off(start);
                st.stack.push(Value::list(items));
            }
            Op::BuildStr(s) => {
                let site = &prog.str_sites[s as usize];
                let start = st.stack.len() - site.exprs as usize;
                let mut out = String::new();
                let mut k = start;
                for p in &site.parts {
                    match p {
                        Some(t) => out.push_str(t),
                        None => {
                            fmt_value(&st.stack[k], false, &mut out);
                            k += 1;
                        }
                    }
                }
                st.stack.truncate(start);
                st.stack.push(Value::string(out));
            }
            Op::InitModule(m) => {
                if st.mods[m as usize].0 {
                    st.stack.push(Value::Unit);
                } else {
                    st.mods[m as usize].0 = true;
                    push_frame!(prog.mod_sites[m as usize].chunk);
                }
            }
            Op::Require(i) | Op::Ensure(i) => match pop!() {
                Value::Bool(true) | Value::Int(1) => {}
                Value::Bool(false) | Value::Int(0) => {
                    let site = &prog.contracts[i as usize];
                    let call = call_span(&st, prog);
                    let vals: Vec<(&str, &Value)> = site.vals.iter().map(|(n, s)| (n.as_str(), &st.stack[base + *s as usize])).collect();
                    fail!(if matches!(op, Op::Require(_)) { it.x021(&site.fname, site.clause, call, &vals) } else { it.x022(&site.fname, site.clause, call, &vals) });
                }
                other => fail!(it.x018(span!(), &other)),
            },
            // everything that is not on a hot path lives in two functions of its own, so this loop stays small
            Op::MutPlace(_) | Op::PyExplicit { .. } | Op::PyBare(_) | Op::PyName(_) | Op::PyGlobal(_) => {
                // `ip` goes in and comes back by value: its address must not escape, the loop keeps it in a register
                match host!(cold_host(it, prog, op, base, cur, ip)) {
                    Ok(n) => ip = n,
                    Err(d) => fail!(d),
                }
            }
            other => {
                match cold(it, &mut st, prog, other, base, cur, ip) {
                    Ok(n) => ip = n,
                    Err(d) => fail!(d),
                }
            }
        }
    }
}

/// The instructions that are not on a hot path and call no user code.
#[inline(never)]
fn cold(it: &mut Interp<'_>, st: &mut VmState, prog: &Compiled, op: Op, base: usize, cur: usize, mut ip_val: usize) -> Result<usize, Diagnostic> {
    let ip = &mut ip_val;
    macro_rules! fail {
        ($e:expr) => {{
            return Err($e);
        }};
    }
    macro_rules! tri {
        ($e:expr) => {
            match $e {
                Ok(v) => v,
                Err(c) => return Err(ctl(c)),
            }
        };
    }
    macro_rules! pop {
        () => {
            st.stack.pop().expect("stack")
        };
    }
    macro_rules! span {
        () => {
            prog.chunks[cur].spans[*ip - 1]
        };
    }
    match op {
            Op::AssignRead(g) => match &st.globals[g as usize] {
                Some(v) => {
                    let v = v.clone();
                    st.stack.push(v);
                }
                None => {
                    let sp = span!();
                    fail!(undefined(it, st, prog, &prog.global_names[g as usize], sp, true, cur));
                }
            },
            Op::RangeArg => {
                if !matches!(st.stack.last(), Some(Value::Int(_))) {
                    let v = pop!();
                    if let Value::Big(_) = v {
                        fail!(crate::interp::small_int_diag(span!(), "حد الحلقة", &v));
                    }
                    fail!(it.x002_range(span!(), &v));
                }
            }
            Op::IterInit(h) => {
                let v = pop!();
                let list = match v {
                    Value::List(l) => Value::List(l),
                    Value::Str(s) => Value::list(s.graphemes(true).map(Value::str).collect()),
                    Value::Dict(d) => Value::list(d.keys().map(|k| k.to_value()).collect()),
                    Value::Buf(b) => Value::list(tri!(stdlib::mem::elements(&Value::Buf(b), span!()))),
                    other => fail!(it.x002_iterate(span!(), &other)),
                };
                st.stack[base + h as usize] = list;
                st.stack[base + h as usize + 1] = Value::Int(0);
            }
            Op::Shuffle(s) => {
                let sh = &prog.shuffles[s as usize];
                let start = st.stack.len() - sh.given as usize;
                let mut given: Vec<Option<Value>> = st.stack.drain(start..).map(Some).collect();
                for src in &sh.map {
                    match src {
                        Src::Given(k) => st.stack.push(given[*k as usize].take().expect("arg")),
                        Src::Const(c) => st.stack.push(prog.consts[*c as usize].clone()),
                    }
                }
            }
            Op::MakeClosure(s) => {
                let site = &prog.closure_sites[s as usize];
                let caps = capture(st, site, base);
                let kind = match &site.kind {
                    CKind::Def(d) => ClosureKind::Def(d.clone()),
                    CKind::Lambda(l) => ClosureKind::Lambda(l.clone()),
                };
                st.stack.push(Value::Func(Rc::new(Closure {
                    name: site.name.clone(),
                    recv: None,
                    kind,
                    captures: RefCell::new(Rc::new(caps)),
                    globals: it.frame().globals.clone(),
                    vm_chunk: site.chunk,
                })));
            }
            Op::SetCaptures(s) => {
                let site = &prog.closure_sites[s as usize];
                if let Value::Func(c) = &st.stack[base + site.target as usize] {
                    if c.vm_chunk == site.chunk {
                        *c.captures.borrow_mut() = Rc::new(capture(st, site, base));
                    }
                }
            }
            Op::FnValue(f) => {
                let v = fn_value(it, st, prog, f as usize);
                st.stack.push(v);
            }
            Op::ParamRequired(s) => {
                let site = &prog.req_sites[s as usize];
                if is_unset(&st.stack[base + site.slot as usize]) {
                    let ch = &prog.chunks[cur];
                    let p = &ch.params[site.pidx as usize];
                    let names = ch.params.iter().map(|p| p.name.as_str()).collect();
                    fail!(it.x008_missing(call_span(st, prog), &ch.name, &missing_label(p.prep.as_deref(), &p.name), names));
                }
            }
            Op::ParamCoerce(s) => {
                let site = &prog.coerce_sites[s as usize];
                let sp = st.arg_spans[st.arg_spans.len() - site.nparams as usize + site.idx as usize];
                let v = std::mem::replace(&mut st.stack[base + site.slot as usize], Value::Unit);
                let v = tri!(it.coerce(v, &site.ty, &site.what, sp));
                st.stack[base + site.slot as usize] = v;
            }
            Op::Coerce(s) => {
                let site = &prog.coerce_sites[s as usize];
                let v = pop!();
                let v = tri!(it.coerce(v, &site.ty, &site.what, site.span));
                st.stack.push(v);
            }
            Op::RetCoerce(s) => {
                let site = &prog.ret_sites[s as usize];
                let v = pop!();
                let v = tri!(it.finish_return(v, &site.ty, &site.fname));
                st.stack.push(v);
            }
            Op::KeyCheck => {
                if Key::from_value(st.stack.last().expect("stack")).is_none() {
                    let v = pop!();
                    fail!(it.x002_key(span!(), &v));
                }
            }
            Op::MakeDict(n) => {
                let start = st.stack.len() - 2 * n as usize;
                let mut d = crate::seq::Dict::default();
                let mut vals = st.stack.drain(start..);
                while let (Some(k), Some(v)) = (vals.next(), vals.next()) {
                    d.insert(Key::from_value(&k).expect("checked"), v);
                }
                drop(vals);
                st.stack.push(Value::Dict(Rc::new(d)));
            }
            Op::GetField(s) => {
                let site = &prog.field_sites[s as usize];
                let o = pop!();
                let v = tri!(it.get_field_value(&o, &site.name, site.span));
                st.stack.push(v);
            }
            Op::Index(s) => {
                let [sp, isp] = prog.index_sites[s as usize];
                let i = pop!();
                let o = pop!();
                let v = tri!(it.index_value(&o, &i, sp, isp));
                st.stack.push(v);
            }
            Op::PlaceAssign(s) => {
                let asite = &prog.assign_sites[s as usize];
                let site = &prog.place_sites[asite.place as usize];
                let start = st.stack.len() - site.nidx as usize;
                let idx = st.stack.split_off(start);
                let rhs = pop!();
                let path = make_path(site, idx);
                let v = match &asite.op {
                    None => rhs,
                    Some((bop, sp)) => {
                        let mut old = match asite.read {
                            ReadRef::Local(s) => st.stack[base + s as usize].clone(),
                            ReadRef::Global(g) => match &st.globals[g as usize] {
                                Some(v) => v.clone(),
                                None => fail!(undefined(it, st, prog, &site.root_name, site.root_span, false, cur)),
                            },
                            ReadRef::GlobalOr(a) => {
                                let (g, c) = prog.alts[a as usize];
                                st.globals[g as usize].clone().unwrap_or_else(|| prog.consts[c as usize].clone())
                            }
                            ReadRef::Const(c) => prog.consts[c as usize].clone(),
                            ReadRef::Undefined => fail!(undefined(it, st, prog, &site.root_name, site.root_span, false, cur)),
                        };
                        for stp in &path {
                            old = tri!(match stp {
                                Step::Field(n, sp) => it.get_field_value(&old, &Ident { name: n.clone(), span: *sp }, *sp),
                                Step::Index(i, sp) => it.index_value(&old, i, *sp, *sp),
                            });
                        }
                        tri!(it.binary_values(*bop, &old, &rhs, sp[0], sp[1], sp[2]))
                    }
                };
                if let Err(d) = place_set(it, st, prog, site, path, v, base, cur) {
                    fail!(d);
                }
            }
            Op::PlaceStore(s) => {
                if let Some(v) = st.inout.take() {
                    let site = &prog.place_sites[s as usize];
                    let idx: Vec<Value> = match site.hidden {
                        Some(h) => (0..site.nidx as usize).map(|k| st.stack[base + h as usize + k].clone()).collect(),
                        None => Vec::new(),
                    };
                    let path = make_path(site, idx);
                    if let Err(d) = place_set(it, st, prog, site, path, v, base, cur) {
                        fail!(d);
                    }
                }
            }
            Op::Try(s) => {
                let site = &prog.try_sites[s as usize];
                let v = pop!();
                match tri!(it.try_split(v, site.inner)) {
                    Ok(x) => st.stack.push(x),
                    Err(failure) => {
                        if site.land == u32::MAX {
                            fail!(it.x012(site.span, &failure));
                        }
                        // فشل / لا شيء inside a function: the function returns it
                        st.stack.truncate(base + prog.chunks[cur].nlocals);
                        st.stack.push(failure);
                        *ip = site.land as usize;
                    }
                }
            }
            Op::MatchArm(s) => {
                let site = &prog.match_sites[s as usize];
                let v = st.stack[base + site.scrut as usize].clone();
                let mut binds: Vec<(String, Value)> = Vec::new();
                if tri!(it.match_pattern(&site.pattern, &v, &mut binds)) {
                    if binds.len() != site.nbinds as usize {
                        fail!(internal());
                    }
                    for (k, (_, val)) in binds.into_iter().enumerate() {
                        st.stack[base + site.first as usize + k] = val;
                    }
                } else {
                    *ip = site.next as usize;
                }
            }
            Op::MatchFail(h) => {
                let v = st.stack[base + h as usize].clone();
                fail!(it.x011(span!(), &v));
            }
            Op::MakeModule(m) => {
                if st.mods[m as usize].1.is_none() {
                    let site = &prog.mod_sites[m as usize];
                    let mut members: crate::smap::SMap<Value> = crate::smap::SMap::new();
                    for (name, src) in &site.members {
                        let v = match src {
                            MemberSrc::Global(g) => st.globals[*g as usize].clone(),
                            MemberSrc::Fn(f) => Some(fn_value(it, st, prog, *f as usize)),
                            MemberSrc::Const(c) => Some(prog.consts[*c as usize].clone()),
                        };
                        if let Some(v) = v {
                            members.insert(name.clone(), v);
                        }
                    }
                    st.mods[m as usize].1 = Some(Value::Module(Rc::new(ModuleVal { name: site.name.clone(), members })));
                }
                let v = st.mods[m as usize].1.clone().expect("module value");
                st.stack.push(v);
            }
            Op::PyUse(s) => {
                let site = &prog.py_sites[s as usize];
                if let Some(m) = site.module {
                    tri!(it.use_pylib(m, site.native, site.span));
                }
            }
            Op::PyCheck(s) => {
                let site = &prog.py_sites[s as usize];
                let (hk, mf) = py_lookups(st, site, base);
                tri!(it.py_explicit_with(&site.head, &site.m, site.m_span, hk, mf));
            }
            Op::PyModArg { site, skip } => {
                let site = &prog.py_sites[site as usize];
                let (hk, mf) = py_lookups(st, site, base);
                if tri!(it.py_explicit_with(&site.head, &site.m, site.m_span, hk, mf)).is_some() {
                    st.stack.push(Value::Unit);
                    *ip = skip as usize;
                }
            }
            Op::Fail(i) => fail!(raise(it, st, prog, i, cur)),
            Op::CheckGlobal(g) => {
                if st.globals[g as usize].is_none() {
                    let sp = span!();
                    fail!(undefined(it, st, prog, &prog.global_names[g as usize], sp, false, cur));
                }
            }
            _ => return Err(internal()),
    }
    Ok(*ip)
}

/// The rare instructions that call into the interpreter where user code may run (the state is parked like in `exec`).
#[inline(never)]
fn cold_host<'a>(it: &mut Interp<'a>, prog: &Compiled, op: Op, base: usize, cur: usize, mut ip_val: usize) -> Result<usize, Diagnostic> {
    let ip = &mut ip_val;
    let p = state(it);
    if p.is_null() {
        return Err(internal());
    }
    // SAFETY: as in `exec`
    let mut st: &mut VmState = unsafe { &mut *p };
    macro_rules! fail {
        ($e:expr) => {{
            return Err($e);
        }};
    }
    macro_rules! tri {
        ($e:expr) => {
            match $e {
                Ok(v) => v,
                Err(c) => fail!(ctl(c)),
            }
        };
    }
    macro_rules! host {
        ($e:expr) => {{
            let r = $e;
            let p = state(it);
            if p.is_null() {
                return Err(internal());
            }
            // SAFETY: as in `exec`
            st = unsafe { &mut *p };
            r
        }};
    }
    match op {
            Op::MutPlace(s) => {
                let site = &prog.mut_sites[s as usize];
                let MutKind::Path(p) = site.place else { unreachable!() };
                let psite = &prog.place_sites[p as usize];
                let start = st.stack.len() - psite.nidx as usize;
                let idx = st.stack.split_off(start);
                let start = st.stack.len() - site.names.len();
                let vals = st.stack.split_off(start);
                let path = make_path(psite, idx);
                let r = match psite.write {
                    Ok(r) => r,
                    Err(f) => fail!(raise(it, &st, prog, f, cur)),
                };
                let Some(mut root) = take_root(&mut st, r, base) else {
                    fail!(undefined(it, &st, prog, &psite.root_name, psite.root_span, true, cur));
                };
                let (name, sp) = (site.builtin.name, site.span);
                let mut a = Some(build_args(vals, &site.names));
                let res = host!({
                    let mut f = |i: &mut Interp<'a>, leaf: &mut Value| stdlib::apply_mutating(i, name, leaf, a.take().unwrap_or_default(), sp);
                    it.walk(&mut root, &path, LeafOp::Mutate(&mut f), sp)
                });
                put_root(&mut st, r, base, root);
                st.stack.push(tri!(res));
            }
            Op::PyExplicit { site, end } => {
                let site = &prog.py_sites[site as usize];
                let (hk, mf) = py_lookups(&st, site, base);
                if let Some(ui) = tri!(it.py_explicit_with(&site.head, &site.m, site.m_span, hk, mf)) {
                    let start = st.stack.len() - site.names.len();
                    let vals = st.stack.split_off(start);
                    let mut ev = call_args(vals, &site.names, &site.arg_spans);
                    ev.remove(site.ai as usize);
                    let module: &'static crate::pylib::PyModule = it.py_used[ui].module;
                    let Some(entry) = module.member(&site.head.name) else { fail!(internal()) };
                    let sp = site.span;
                    let r = host!(it.py_call(ui, entry, ev, sp));
                    st.stack.push(tri!(r));
                    *ip = end as usize;
                }
            }
            Op::PyBare(s) => {
                let site = &prog.py_sites[s as usize];
                let start = st.stack.len() - site.names.len();
                let vals = st.stack.split_off(start);
                let ev = call_args(vals, &site.names, &site.arg_spans);
                let r = host!(it.py_try_bare(&site.head, ev, site.span));
                match tri!(r) {
                    Ok(v) => st.stack.push(v),
                    Err(_) => fail!(undefined(it, &st, prog, &site.head.name, site.head.span, false, cur)),
                }
            }
            Op::PyGlobal(s) => {
                let site = &prog.py_sites[s as usize];
                let Known::Global(g, _) = site.head_known else { fail!(internal()) };
                match &st.globals[g as usize] {
                    Some(v) => {
                        let v = v.clone();
                        st.stack.push(v);
                    }
                    None => {
                        let r = host!(it.py_bare_name(&site.head.name, site.span));
                        match tri!(r) {
                            Some(v) => st.stack.push(v),
                            None => fail!(undefined(it, &st, prog, &site.head.name, site.head.span, false, cur)),
                        }
                    }
                }
            }
            Op::PyName(s) => {
                let site = &prog.py_sites[s as usize];
                let r = host!(it.py_bare_name(&site.head.name, site.span));
                match tri!(r) {
                    Some(v) => st.stack.push(v),
                    None => fail!(undefined(it, &st, prog, &site.head.name, site.head.span, false, cur)),
                }
            }
            _ => fail!(internal()),
    }
    Ok(*ip)
}
