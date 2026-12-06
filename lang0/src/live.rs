//! The live piece (switch `حي`, off; spec `قرارات/تعريف-حي-مواصفة.md`): a list remembers what an aggregate or a filter found in
//! its first `n` elements, so after appends only the new ones are read. The memory lives in the list itself (`seq::List`):
//! `push` keeps it, every other way to change the content drops it, and a copy starts without it. The folds go on from
//! where they stopped, in the same order, so the result is the same to the last bit as computing from the start.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::ast::{BinOp, ExprKind, StrPart, UnaryOp};
use crate::seq::List;
use crate::value::{ClosureKind, Value};

/// The state of a running sum: the exact integer part, or the float it became.
#[derive(Clone)]
pub struct Sum {
    pub int: Value,
    pub float: f64,
    pub is_float: bool,
}

impl Default for Sum {
    fn default() -> Self {
        Sum { int: Value::Int(0), float: 0.0, is_float: false }
    }
}

/// A filter whose predicate is a comparison with a written value.
#[derive(Clone, PartialEq)]
pub struct FilterKey {
    op: BinOp,
    rhs: Lit,
}

#[derive(Clone, PartialEq)]
enum Lit {
    Int(i64),
    /// The bits: two spellings of one float are the same predicate, and nothing else is.
    Float(u64),
    Str(String),
    Bool(bool),
}

#[derive(Default)]
struct Memory {
    sum: Option<(usize, Sum)>,
    max: Option<(usize, Value)>,
    min: Option<(usize, Value)>,
    filters: Vec<(FilterKey, usize, Rc<List>)>,
}

/// The slot inside `seq::List`.
#[derive(Default)]
pub struct Slot(RefCell<Option<Box<Memory>>>);

/// A copy of a list is about to differ from it: it starts with nothing.
impl Clone for Slot {
    fn clone(&self) -> Self {
        Slot::default()
    }
}

/// Filters remembered per list.
const FILTERS: usize = 4;

/// How the piece behaves in one run. The interpreter runs on a thread of its own, so the caller's choice travels there
/// (`settings` then `carry`).
#[derive(Clone, Copy)]
pub struct Settings {
    on: bool,
    /// The shortest list worth remembering.
    min: usize,
    /// A planted bug of the tests: changes no longer drop the memory.
    fault: bool,
}

thread_local! {
    static HERE: Cell<Option<Settings>> = const { Cell::new(None) };
    static TEST: Cell<(usize, bool)> = const { Cell::new((64, false)) };
}

/// Reads that went on from a remembered state: sums, largest / smallest, filters.
static REUSED: [AtomicU64; 3] = [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)];

pub fn settings() -> Settings {
    HERE.with(|c| c.get()).unwrap_or_else(|| {
        let (min, fault) = TEST.with(|t| t.get());
        Settings { on: crate::config::nahw().hayy, min, fault }
    })
}

pub fn carry(s: Settings) {
    HERE.with(|c| c.set(Some(s)));
}

/// Tests: the shortest list worth remembering, and the planted bug.
pub fn set_for_test(min: usize, fault: bool) {
    TEST.with(|t| t.set((min, fault)));
}

/// Tests: how many reads went on from a remembered state (all threads).
pub fn reused() -> [u64; 3] {
    [0, 1, 2].map(|k| REUSED[k].load(Ordering::Relaxed))
}

/// Should this list be remembered, in this run?
pub fn wanted(l: &List) -> bool {
    let s = settings();
    // under a memory limit what is kept would move where the limit is met: nothing is remembered then
    s.on && !crate::stdlib::mem::limited() && !l.is_empty() && l.len() >= s.min
}

impl Slot {
    /// The content changed some other way than by an append.
    #[inline]
    pub fn forget(&mut self) {
        if self.0.get_mut().is_some() {
            self.drop_memory();
        }
    }

    #[cold]
    fn drop_memory(&mut self) {
        if !settings().fault {
            *self.0.get_mut() = None;
        }
    }

    fn take<T>(&self, kind: usize, len: usize, f: impl FnOnce(&mut Memory) -> Option<(usize, T)>) -> Option<(usize, T)> {
        // `seen > len` cannot happen (a removal drops the memory); the planted fault of the tests makes it happen
        let found = self.0.borrow_mut().as_mut().and_then(|m| f(m)).filter(|(seen, _)| *seen <= len);
        if found.is_some() {
            REUSED[kind].fetch_add(1, Ordering::Relaxed);
        }
        found
    }

    fn put(&self, f: impl FnOnce(&mut Memory)) {
        f(self.0.borrow_mut().get_or_insert_with(Default::default))
    }

    pub fn sum(&self, len: usize) -> (usize, Sum) {
        self.take(0, len, |m| m.sum.take()).unwrap_or_default()
    }

    pub fn set_sum(&self, seen: usize, s: Sum) {
        self.put(|m| m.sum = Some((seen, s)))
    }

    pub fn extreme(&self, len: usize, max: bool) -> Option<(usize, Value)> {
        self.take(1, len, |m| if max { m.max.take() } else { m.min.take() })
    }

    pub fn set_extreme(&self, seen: usize, max: bool, best: Value) {
        self.put(|m| *(if max { &mut m.max } else { &mut m.min }) = Some((seen, best)))
    }

    pub fn filter(&self, len: usize, key: &FilterKey) -> Option<(usize, Rc<List>)> {
        self.take(2, len, |m| {
            let k = m.filters.iter().position(|f| f.0 == *key)?;
            let (_, seen, out) = m.filters.remove(k);
            Some((seen, out))
        })
    }

    pub fn set_filter(&self, key: FilterKey, seen: usize, out: Rc<List>) {
        self.put(|m| {
            if m.filters.len() == FILTERS {
                m.filters.remove(0);
            }
            m.filters.push((key, seen, out));
        })
    }
}

/// A value whose comparison with a written value can never change or have an effect.
pub fn plain(v: &Value) -> bool {
    matches!(v, Value::Int(_) | Value::Big(_) | Value::Float(_) | Value::Str(_) | Value::Bool(_))
}

/// The key of a predicate `%ع <comparison> <written value>` (what `التي` makes of `ق التي أكبر من 5`); anything else has none.
pub fn filter_key(predicate: &Value) -> Option<FilterKey> {
    let Value::Func(c) = predicate else { return None };
    let ClosureKind::Lambda(def) = &c.kind else { return None };
    let [param] = def.params.as_slice() else { return None };
    let ExprKind::Binary { op, left, right } = &def.body.kind else { return None };
    if !matches!(op, BinOp::Eq | BinOp::NotEq | BinOp::Lt | BinOp::LtEq | BinOp::Gt | BinOp::GtEq) || !matches!(&left.kind, ExprKind::Name(n) if n.name == param.name) {
        return None;
    }
    let rhs = match &right.kind {
        ExprKind::Int(n) => Lit::Int(*n),
        ExprKind::Float(f) => Lit::Float(f.to_bits()),
        ExprKind::Bool(b) => Lit::Bool(*b),
        ExprKind::Str(parts) => {
            let mut s = String::new();
            for p in parts {
                let StrPart::Text(t) = p else { return None };
                s.push_str(t);
            }
            Lit::Str(s)
        }
        ExprKind::Unary { op: UnaryOp::Neg, expr } => match &expr.kind {
            ExprKind::Int(n) => Lit::Int(n.checked_neg()?),
            ExprKind::Float(f) => Lit::Float((-f).to_bits()),
            _ => return None,
        },
        _ => return None,
    };
    Some(FilterKey { op: *op, rhs })
}
