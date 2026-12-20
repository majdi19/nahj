//! استنتاج الأنواع: اتحاد (unification) على مجموعة فرعية. كل دالة إما «محكمة» (كل أنواعها معروفة) أو «مرنة» (سبب + سطر).
use crate::ast::*;
use crate::lexer::normalize_ident;
use crate::parser::{INDEX_FN, PUT_HIDDEN, RANGE_DOWN_FN, RANGE_FN, SAY_FN};
use crate::span::{SourceMap, Span};
use std::collections::{HashMap, HashSet};

thread_local! {
    /// تعدادات تحوي نفسها مباشرةً (أشجار): تُخزَّن في `Rc` فيصير النسخ O(1) وتبقى دلالة القيمة (لا تعديل داخلها)
    pub static BOXED: std::cell::RefCell<HashSet<usize>> = std::cell::RefCell::new(HashSet::new());
}
pub fn is_boxed(e: usize) -> bool {
    BOXED.with(|b| b.borrow().contains(&e))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prim {
    Int,
    Float,
    Bool,
    Str,
    Unit,
    Err,
    Num, // صحيح أو عشري بحسب القيمة وقت التشغيل
}

#[derive(Clone)]
enum Node {
    Var(Option<usize>),
    P(Prim),
    List(usize),
    Dict(usize, usize),
    Rec(usize),
    Enm(usize),
    Res(usize),
    Opt(usize),
}

#[derive(Clone, Copy)]
pub enum Shape {
    Var,
    Prim(Prim),
    List(usize),
    Dict(usize, usize),
    Rec(usize),
    Enm(usize),
    Res(usize),
    Opt(usize),
}

#[derive(Clone, PartialEq, Debug)]
pub enum RTy {
    Int,
    Float,
    Bool,
    Str,
    Unit,
    Err,
    Num,
    Res(Box<RTy>),
    Opt(Box<RTy>),
    List(Box<RTy>),
    Dict(Box<RTy>, Box<RTy>),
    Rec(usize),
    Enm(usize),
}

impl RTy {
    pub fn rust(&self) -> String {
        match self {
            RTy::Int => "I".into(),
            RTy::Float => "f64".into(),
            RTy::Bool => "bool".into(),
            RTy::Str => "String".into(),
            RTy::Unit => "()".into(),
            RTy::Err => "String".into(),
            RTy::Num => "crate::l0::value::Value".into(),
            RTy::Res(t) => format!("Result<{}, String>", t.rust()),
            RTy::Opt(t) => format!("Option<{}>", t.rust()),
            RTy::List(t) => format!("Vec<{}>", t.rust()),
            RTy::Dict(k, v) => format!("rt::Dict<{}, {}>", k.rust(), v.rust()),
            RTy::Rec(id) => format!("R{}", id),
            RTy::Enm(id) => if is_boxed(*id) { format!("std::rc::Rc<E{}>", id) } else { format!("E{}", id) },
        }
    }
}

#[derive(Clone, Debug)]
pub struct Flex {
    pub reason: String,
    pub span: Span,
}

type R<T> = Result<T, Flex>;

#[derive(Default)]
pub struct Store {
    nodes: Vec<Node>,
}

impl Store {
    fn fresh(&mut self) -> usize {
        self.nodes.push(Node::Var(None));
        self.nodes.len() - 1
    }
    fn prim(&mut self, p: Prim) -> usize {
        self.nodes.push(Node::P(p));
        self.nodes.len() - 1
    }
    fn list(&mut self, e: usize) -> usize {
        self.nodes.push(Node::List(e));
        self.nodes.len() - 1
    }
    fn dict(&mut self, k: usize, v: usize) -> usize {
        self.nodes.push(Node::Dict(k, v));
        self.nodes.len() - 1
    }
    fn res(&mut self, t: usize) -> usize {
        self.nodes.push(Node::Res(t));
        self.nodes.len() - 1
    }
    fn opt(&mut self, t: usize) -> usize {
        self.nodes.push(Node::Opt(t));
        self.nodes.len() - 1
    }
    fn enm(&mut self, id: usize) -> usize {
        self.nodes.push(Node::Enm(id));
        self.nodes.len() - 1
    }
    fn rec(&mut self, id: usize) -> usize {
        self.nodes.push(Node::Rec(id));
        self.nodes.len() - 1
    }
    pub fn shape(&self, t: usize) -> Shape {
        match &self.nodes[self.find(t)] {
            Node::Var(_) => Shape::Var,
            Node::P(p) => Shape::Prim(*p),
            Node::List(e) => Shape::List(*e),
            Node::Dict(k, v) => Shape::Dict(*k, *v),
            Node::Rec(id) => Shape::Rec(*id),
            Node::Enm(id) => Shape::Enm(*id),
            Node::Res(t) => Shape::Res(*t),
            Node::Opt(t) => Shape::Opt(*t),
        }
    }
    fn find(&self, mut t: usize) -> usize {
        while let Node::Var(Some(n)) = self.nodes[t] {
            t = n;
        }
        t
    }
    fn is_var(&self, t: usize) -> bool {
        matches!(self.nodes[self.find(t)], Node::Var(None))
    }
    fn occurs(&self, v: usize, t: usize) -> bool {
        let t = self.find(t);
        if t == v {
            return true;
        }
        match self.nodes[t] {
            Node::List(e) => self.occurs(v, e),
            Node::Dict(k, x) => self.occurs(v, k) || self.occurs(v, x),
            Node::Res(e) | Node::Opt(e) => self.occurs(v, e),
            _ => false,
        }
    }
    pub fn name(&self, t: usize) -> String {
        match &self.nodes[self.find(t)] {
            Node::Var(_) => "؟".into(),
            Node::P(Prim::Int) => w!(type.int).into(),
            Node::P(Prim::Float) => w!(type.float).into(),
            Node::P(Prim::Bool) => w!(type.bool).into(),
            Node::P(Prim::Str) => w!(type.text).into(),
            Node::P(Prim::Unit) => w!(variant.none).into(),
            Node::P(Prim::Err) => w!(type.error).into(),
            Node::P(Prim::Num) => "عدد_مختلط".into(),
            Node::List(e) => format!("قائمة[{}]", self.name(*e)),
            Node::Dict(k, v) => format!("قاموس[{}، {}]", self.name(*k), self.name(*v)),
            Node::Rec(id) => format!("سجل#{}", id),
            Node::Enm(id) => format!("تعداد#{}", id),
            Node::Res(t) => format!("نتيجة[{}]", self.name(*t)),
            Node::Opt(t) => format!("خيار[{}]", self.name(*t)),
        }
    }
    fn unify(&mut self, a: usize, b: usize) -> Result<(), String> {
        let (a, b) = (self.find(a), self.find(b));
        if a == b {
            return Ok(());
        }
        match (self.nodes[a].clone(), self.nodes[b].clone()) {
            (Node::Var(_), _) => {
                if self.occurs(a, b) {
                    return Err("نوع دائري".into());
                }
                self.nodes[a] = Node::Var(Some(b));
                Ok(())
            }
            (_, Node::Var(_)) => self.unify(b, a),
            (Node::P(x), Node::P(y)) if x == y => {
                self.nodes[b] = Node::Var(Some(a));
                Ok(())
            }
            (Node::P(x @ (Prim::Int | Prim::Float | Prim::Num)), Node::P(y @ (Prim::Int | Prim::Float | Prim::Num))) => {
                let _ = (x, y);
                self.nodes[a] = Node::P(Prim::Num);
                self.nodes[b] = Node::Var(Some(a));
                Ok(())
            }
            (Node::List(x), Node::List(y)) => self.unify(x, y),
            (Node::Dict(k1, v1), Node::Dict(k2, v2)) => {
                self.unify(k1, k2)?;
                self.unify(v1, v2)
            }
            (Node::Rec(x), Node::Rec(y)) if x == y => Ok(()),
            (Node::Enm(x), Node::Enm(y)) if x == y => Ok(()),
            (Node::Res(x), Node::Res(y)) | (Node::Opt(x), Node::Opt(y)) => self.unify(x, y),
            _ => Err(format!("تعارض أنواع: {} و{}", self.name(a), self.name(b))),
        }
    }
    pub fn resolve(&self, t: usize) -> Option<RTy> {
        match &self.nodes[self.find(t)] {
            Node::Var(_) => None,
            Node::P(Prim::Int) => Some(RTy::Int),
            Node::P(Prim::Float) => Some(RTy::Float),
            Node::P(Prim::Bool) => Some(RTy::Bool),
            Node::P(Prim::Str) => Some(RTy::Str),
            Node::P(Prim::Unit) => Some(RTy::Unit),
            Node::P(Prim::Err) => Some(RTy::Err),
            Node::P(Prim::Num) => Some(RTy::Num),
            Node::Res(t) => Some(RTy::Res(Box::new(self.resolve(*t)?))),
            Node::Opt(t) => Some(RTy::Opt(Box::new(self.resolve(*t)?))),
            Node::List(e) => Some(RTy::List(Box::new(self.resolve(*e)?))),
            Node::Dict(k, v) => Some(RTy::Dict(Box::new(self.resolve(*k)?), Box::new(self.resolve(*v)?))),
            Node::Rec(id) => Some(RTy::Rec(*id)),
            Node::Enm(id) => Some(RTy::Enm(*id)),
        }
    }
    fn prim_of(&self, t: usize) -> Option<Prim> {
        match self.nodes[self.find(t)] {
            Node::P(p) => Some(p),
            _ => None,
        }
    }
    fn elem_of(&self, t: usize) -> Option<usize> {
        match self.nodes[self.find(t)] {
            Node::List(e) => Some(e),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Need {
    Num,        // صحيح أو عشري
    NumOrStr,   // للجمع
    Ord,        // صحيح أو عشري أو نص
    Display,    // قيمة تُطبع/تُدرج في نص: أولي أو قائمة أولية
    PrimElem,   // عنصر قائمة: أولي
    DictKey,    // مفتاح قاموس: صحيح أو نص
    Known,      // يجب أن يكون معروفًا
    NoNum,      // ممنوع أن يكون (أو يحوي) عددًا مختلطًا
    Bin(usize, usize, u8), // نوع ناتج عملية حسابية يتّسق مع الطرفين (الثالث: 1 قسمة، 2 أس غير ثابت)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum B {
    Say,
    Append,
    Len,
    Sum,
    Abs,
    Sqrt,
    ToFloat,
    ToText,
    Max,
    Min,
    Index,
    Put,
    Round,
    ToInt,
    Avg,
    First,
    Last,
    Contains,
    Chars,
    Starts,
    Ends,
    Replace,
    Filter,
    Keys,
    Values,
    DictGet,
    Remove,
    Item,
    Map,
    Sort,
    Reverse,
    Sorted,
    Reversed,
    Split,
    Join,
    Trim,
    Lines,
    Succeeded,
    Fallback,
    Ord,
    Chr,
}

pub struct FnInfo<'a> {
    pub name: String,
    pub def: Option<&'a FnDef>,
    pub params: Vec<usize>,
    pub ret: usize,
    pub flex: Option<Flex>,
    pub span: Span,
    pub is_main: bool,
    has_value_ret: bool,
    pub recv_rid: Option<usize>,
}

pub struct RecInfo<'a> {
    pub name: String,
    pub fields: Vec<String>,
    pub defaults: Vec<Option<&'a Expr>>,
}

pub struct EnmInfo {
    pub name: String,
    pub variants: Vec<(String, Vec<String>)>,
}

pub struct Cx<'a> {
    pub enums: Vec<EnmInfo>,
    pub enm_fty: HashMap<(usize, String), usize>,
    pub variant_owner: HashMap<String, Vec<(usize, usize)>>,
    pub enm_field_owner: HashMap<String, Vec<usize>>,
    pub recs: Vec<RecInfo<'a>>,
    pub rec_idx: HashMap<String, usize>,
    pub rec_ft: Vec<Vec<usize>>,
    pub field_owners: HashMap<String, Vec<(usize, usize)>>,
    pub bad_types: HashSet<String>,
    pub method_idx: HashMap<String, Vec<(usize, usize)>>,
    pub st: Store,
    pub fns: Vec<FnInfo<'a>>,
    pub fn_idx: HashMap<String, usize>,
    pub globals: HashSet<String>,
    pub etypes: HashMap<usize, usize>,
    pub builtins: HashMap<String, B>,
    scopes: Vec<HashMap<String, usize>>,
    cur: usize,
    checks: Vec<(usize, Need, Span)>,
    pending: Vec<(usize, usize, usize, u8)>,
    const_names: HashSet<String>,
    rng_range: [String; 2],
}

pub fn key(e: &Expr) -> usize {
    e as *const Expr as usize
}

fn fl<T>(reason: impl Into<String>, span: Span) -> R<T> {
    Err(Flex { reason: reason.into(), span })
}

pub fn line_of(sm: &SourceMap, sp: Span) -> usize {
    sm.line_col(sp.file, sp.start).0
}

impl<'a> Cx<'a> {
    pub fn new(prog: &'a Program) -> Cx<'a> {
        let mut builtins = HashMap::new();
        for (w, b) in [
            (SAY_FN, B::Say),
            (w!(fn.append), B::Append),
            (w!(fn.len), B::Len),
            (w!(fn.sum), B::Sum),
            (w!(fn.abs), B::Abs),
            (w!(fn.sqrt), B::Sqrt),
            (w!(fn.float), B::ToFloat),
            (w!(fn.text), B::ToText),
            (w!(fn.max), B::Max),
            (w!(fn.min), B::Min),
            (INDEX_FN, B::Index),
            (PUT_HIDDEN, B::Put),
            (w!(fn.count), B::Len),
            (w!(fn.round), B::Round),
            (w!(fn.int), B::ToInt),
            (w!(fn.avg), B::Avg),
            (w!(fn.first), B::First),
            (w!(fn.last), B::Last),
            (w!(fn.contains), B::Contains),
            (w!(fn.chars), B::Chars),
            (w!(fn.starts), B::Starts),
            (w!(fn.ends), B::Ends),
            (w!(fn.replace), B::Replace),
            (crate::parser::FILTER_FN, B::Filter),
            (w!(fn.keys), B::Keys),
            (w!(fn.values), B::Values),
            (w!(fn.value), B::DictGet),
            (w!(fn.remove), B::Remove),
            (w!(fn.put), B::Put),
            (w!(fn.item), B::Item),
            (w!(fn.map), B::Map),
            (w!(fn.sort), B::Sort),
            (w!(fn.reverse), B::Reverse),
            (w!(fn.sorted), B::Sorted),
            (w!(fn.reversed), B::Reversed),
            (w!(fn.split), B::Split),
            (w!(fn.join), B::Join),
            (w!(fn.trim), B::Trim),
            (w!(fn.lines), B::Lines),
            (w!(fn.succeeded), B::Succeeded),
            (w!(fn.ord), B::Ord),
            (w!(fn.chr), B::Chr),
            ("%عند_الفشل", B::Fallback),
        ] {
            builtins.insert(normalize_ident(w), b);
            builtins.insert(normalize_ident(crate::words::canon(w)), b);
        }
        let mut cx = Cx {
            enums: vec![],
            enm_fty: HashMap::new(),
            variant_owner: HashMap::new(),
            enm_field_owner: HashMap::new(),
            recs: vec![],
            rec_idx: HashMap::new(),
            rec_ft: vec![],
            field_owners: HashMap::new(),
            bad_types: HashSet::new(),
            method_idx: HashMap::new(),
            st: Store::default(),
            pending: vec![],
            const_names: HashSet::new(),
            fns: vec![],
            fn_idx: HashMap::new(),
            globals: HashSet::new(),
            etypes: HashMap::new(),
            builtins,
            scopes: vec![],
            cur: 0,
            checks: vec![],
            rng_range: [RANGE_FN.into(), RANGE_DOWN_FN.into()],
        };
        for s in &prog.stmts {
            match &s.kind {
                StmtKind::Fn(d) => {
                    let name = d.name.name.clone();
                    if cx.fn_idx.contains_key(&name) {
                        continue;
                    }
                    cx.fn_idx.insert(name.clone(), cx.fns.len());
                    cx.fns.push(FnInfo { name, def: Some(d), params: vec![], ret: 0, flex: None, span: d.span, is_main: false, has_value_ret: false, recv_rid: None });
                }
                StmtKind::Bind { name, .. } => {
                    cx.globals.insert(name.name.clone());
                }
                StmtKind::Enum(e) => {
                    let id = cx.enums.len();
                    let mut vs = vec![];
                    for (vi, v) in e.variants.iter().enumerate() {
                        cx.variant_owner.entry(v.name.name.clone()).or_default().push((id, vi));
                        for f in &v.fields {
                            let o = cx.enm_field_owner.entry(f.name.name.clone()).or_default();
                            if !o.contains(&id) {
                                o.push(id);
                            }
                        }
                        vs.push((v.name.name.clone(), v.fields.iter().map(|f| f.name.name.clone()).collect::<Vec<_>>()));
                    }
                    cx.enums.push(EnmInfo { name: e.name.name.clone(), variants: vs });
                }
                StmtKind::Type(t) => {
                    let ok = t.methods.iter().all(|m| !m.def.body.is_empty() && !cx.fn_idx.contains_key(&format!("{}::{}", t.name.name, m.def.name.name))) && t.parents.is_empty() && !t.of_enum && !cx.rec_idx.contains_key(&t.name.name) && t.fields.iter().all(|f| f.default.as_ref().map_or(true, is_const_expr));
                    if ok {
                        let id = cx.recs.len();
                        cx.rec_idx.insert(t.name.name.clone(), id);
                        for (k, f) in t.fields.iter().enumerate() {
                            cx.field_owners.entry(f.name.name.clone()).or_default().push((id, k));
                        }
                        cx.recs.push(RecInfo { name: t.name.name.clone(), fields: t.fields.iter().map(|f| f.name.name.clone()).collect(), defaults: t.fields.iter().map(|f| f.default.as_ref()).collect() });
                        for m in &t.methods {
                            let mut fd = m.def.clone();
                            fd.params.insert(0, Param { prep: None, name: Ident { name: m.recv.clone(), span: m.def.span }, ty: None, default: None });
                            fd.mutating = m.mutating || m.def.mutating;
                            let fd: &'a FnDef = Box::leak(Box::new(fd));
                            let uname = format!("{}::{}", t.name.name, m.def.name.name);
                            let fi = cx.fns.len();
                            cx.fn_idx.insert(uname.clone(), fi);
                            cx.fns.push(FnInfo { name: uname, def: Some(fd), params: vec![], ret: 0, flex: None, span: fd.span, is_main: false, has_value_ret: false, recv_rid: Some(id) });
                            cx.method_idx.entry(m.def.name.name.clone()).or_default().push((id, fi));
                        }
                    } else {
                        cx.bad_types.insert(t.name.name.clone());
                    }
                }
                _ => {}
            }
        }
        let sp = prog.stmts.first().map(|s| s.span).unwrap_or_default();
        cx.fns.push(FnInfo { name: "<الرئيسي>".into(), def: None, params: vec![], ret: 0, flex: None, span: sp, is_main: true, has_value_ret: false, recv_rid: None });
        cx
    }

    /// يحلل البرنامج كله بتكرار حتى لا تتغير مجموعة الدوال المرنة.
    pub fn run(&mut self, prog: &'a Program) {
        collect_consts(&prog.stmts, &mut self.const_names);
        for _round in 0..(self.fns.len() + 4) {
            self.st = Store::default();
            self.etypes.clear();
            self.checks.clear();
            self.pending.clear();
            self.scopes.clear();
            self.cur = self.fns.len() - 1;
            self.enm_fty.clear();
            for id in 0..self.enums.len() {
                for (_, fs) in self.enums[id].variants.clone() {
                    for f in fs {
                        if !self.enm_fty.contains_key(&(id, f.clone())) {
                            let t = self.st.fresh();
                            self.enm_fty.insert((id, f), t);
                        }
                    }
                }
            }
            self.rec_ft = (0..self.recs.len()).map(|r| (0..self.recs[r].fields.len()).map(|_| self.st.fresh()).collect()).collect();
            for r in 0..self.recs.len() {
                for k in 0..self.recs[r].fields.len() {
                    if let Some(d) = self.recs[r].defaults[k] {
                        if let Ok(t) = self.expr(d) {
                            let ft = self.rec_ft[r][k];
                            let _ = self.st.unify(ft, t);
                        }
                    }
                }
            }
            self.checks.clear();
            for i in 0..self.fns.len() {
                self.fns[i].has_value_ret = false;
                let ps = self.fns[i].def.map(|d| d.params.len()).unwrap_or(0);
                let params: Vec<usize> = (0..ps).map(|_| self.st.fresh()).collect();
                let ret = self.st.fresh();
                self.fns[i].params = params;
                self.fns[i].ret = ret;
            }
            let mut changed = false;
            let mut per_fn_checks: Vec<Vec<(usize, Need, Span)>> = vec![vec![]; self.fns.len()];
            for i in 0..self.fns.len() {
                if self.fns[i].flex.is_some() {
                    continue;
                }
                self.checks.clear();
                self.cur = i;
                if let Err(f) = self.infer_fn(i, prog) {
                    self.fns[i].flex = Some(f);
                    changed = true;
                }
                per_fn_checks[i] = std::mem::take(&mut self.checks);
            }
            self.apply_pending();
            // الفحوص المؤجلة: بعد انتهاء الاتحاد على كل الدوال
            for i in 0..self.fns.len() {
                if self.fns[i].flex.is_some() {
                    continue;
                }
                if let Some(f) = self.finalize(i, &per_fn_checks[i]) {
                    self.fns[i].flex = Some(f);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        self.compute_boxed();
    }

    /// نواتج القسمة/الأس غير الثابت حين كان الطرفان مجهولين وقت الاستنتاج: تُحسب بعد اكتمال الاتحاد
    fn apply_pending(&mut self) {
        let pend = self.pending.clone();
        for _ in 0..5 {
            let mut ch = false;
            for &(lt, rt, res, kind) in &pend {
                let (a, b) = (self.st.prim_of(lt), self.st.prim_of(rt));
                let exp = match (a, b) {
                    (Some(Prim::Num), Some(Prim::Int | Prim::Float | Prim::Num)) | (Some(Prim::Int | Prim::Float), Some(Prim::Num)) => Prim::Num,
                    (Some(Prim::Int), Some(Prim::Int)) => match kind { 0 => Prim::Int, 1 => Prim::Float, _ => Prim::Num },
                    (Some(Prim::Int | Prim::Float), Some(Prim::Int | Prim::Float)) => Prim::Float,
                    _ => continue,
                };
                if self.st.prim_of(res) != Some(exp) {
                    let e = self.st.prim(exp);
                    let _ = self.st.unify(res, e);
                    ch = true;
                }
            }
            if !ch {
                break;
            }
        }
        for &(_, _, res, kind) in &pend {
            if kind == 1 && self.st.prim_of(res).is_none() {
                let f = self.st.prim(Prim::Float);
                let _ = self.st.unify(res, f);
            }
        }
    }

    fn finalize(&self, i: usize, checks: &[(usize, Need, Span)]) -> Option<Flex> {
        for &(t, need, sp) in checks {
            let r = self.st.resolve(t);
            let bad = |why: &str| Some(Flex { reason: why.to_string(), span: sp });
            if let Some(rt) = &r {
                if !self.deep_ok(rt, &mut vec![]) {
                    return bad("نوع سجل غير مكتمل");
                }
            }
            match (need, &r) {
                (Need::Known, None) => return bad("نوع غير مستنتج"),
                (_, None) => return bad("نوع غير مستنتج"),
                (Need::NoNum, Some(t)) => {
                    if has_num(t) {
                        return bad("عدد مختلط (صحيح/عشري) في موضع لا يدعمه");
                    }
                }
                (Need::Bin(r, res, kind), Some(a)) => {
                    let (b, c) = (self.st.resolve(r), self.st.resolve(res));
                    let exp = match (&a, &b) {
                        (RTy::Num, Some(RTy::Int | RTy::Float | RTy::Num)) | (RTy::Int | RTy::Float, Some(RTy::Num)) => Some(RTy::Num),
                        (RTy::Int, Some(RTy::Int)) => Some(match kind { 1 => RTy::Float, 2 => RTy::Num, _ => RTy::Int }),
                        (RTy::Int | RTy::Float, Some(RTy::Int | RTy::Float)) => Some(RTy::Float),
                        (RTy::Str, Some(RTy::Str)) => Some(RTy::Str),
                        _ => None,
                    };
                    let native_ok = c == Some(RTy::Num) && matches!(exp, Some(RTy::Int | RTy::Float));
                    if exp.is_none() || (c != exp && !native_ok) {
                        return bad(&format!("نوع ناتج العملية لا يتّسق مع الطرفين [{:?} {:?} -> {:?}، متوقع {:?}]", a, b, c, exp));
                    }
                }
                (Need::Num, Some(RTy::Int | RTy::Float | RTy::Num)) => {}
                (Need::NumOrStr, Some(RTy::Int | RTy::Float | RTy::Num | RTy::Str)) => {}
                (Need::Ord, Some(RTy::Int | RTy::Float | RTy::Num | RTy::Str)) => {}
                (Need::Display, Some(RTy::Int | RTy::Float | RTy::Num | RTy::Bool | RTy::Str | RTy::Dict(..) | RTy::Rec(_) | RTy::Enm(_) | RTy::Res(_) | RTy::Opt(_) | RTy::Err)) => {}
                (Need::Display, Some(RTy::List(e))) if **e != RTy::Unit => {}
                (Need::PrimElem, Some(RTy::Int | RTy::Float | RTy::Num | RTy::Bool | RTy::Str | RTy::List(_) | RTy::Dict(..) | RTy::Rec(_) | RTy::Enm(_) | RTy::Res(_) | RTy::Opt(_) | RTy::Err)) => {}
                (Need::DictKey, Some(RTy::Int | RTy::Str)) => {}
                (Need::Known, Some(_)) => {}
                (n, Some(t)) => return bad(&format!("عملية ({:?}) على نوع لا يدعمها: {:?}", n, t)),
            }
        }
        let f = &self.fns[i];
        for &t in f.params.iter().chain(std::iter::once(&f.ret)) {
            if let Some(rt) = self.st.resolve(t) {
                if !self.deep_ok(&rt, &mut vec![]) {
                    return Some(Flex { reason: "نوع سجل غير مكتمل".into(), span: f.span });
                }
            }
        }
        for (k, &p) in f.params.iter().enumerate() {
            if self.st.resolve(p).is_none() {
                let nm = f.def.map(|d| d.params[k].name.name.clone()).unwrap_or_default();
                return Some(Flex { reason: format!("نوع المعامل «{}» غير مستنتج (لا يُستدعى بنوع معلوم)", nm), span: f.span });
            }
            if matches!(self.st.resolve(p), Some(RTy::Unit)) {
                return Some(Flex { reason: "معامل بلا قيمة".into(), span: f.span });
            }
        }
        match self.st.resolve(f.ret) {
            None => Some(Flex { reason: "نوع الناتج غير مستنتج".into(), span: f.span }),
            _ => None,
        }
    }

    /// هل يحوي النوع المستهدف (سجل `(false,id)` أو تعداد `(true,id)`) مضمَّنًا مباشرة (بلا قائمة/قاموس)؟ عندئذ حجمه لا نهائي في رست
    fn direct_has(&self, t: &RTy, target: (bool, usize), depth: u8) -> bool {
        self.direct_has_x(t, target, depth, false)
    }

    fn direct_has_x(&self, t: &RTy, target: (bool, usize), depth: u8, raw: bool) -> bool {
        if depth > 8 {
            return true;
        }
        match t {
            RTy::Rec(r) => {
                (!target.0 && *r == target.1)
                    || self.rec_ft[*r].iter().any(|&f| self.st.resolve(f).is_some_and(|ft| self.direct_has_x(&ft, target, depth + 1, raw)))
            }
            RTy::Enm(e) => {
                if target.0 && *e == target.1 {
                    return true;
                }
                if !raw && self.enum_cyclic(*e) {
                    return false; // تعداد مغلَّف بـRc: حدّ لا يمتد عبره الحجم
                }
                self.enm_fty.iter().filter(|((x, _), _)| x == e).any(|(_, &f)| self.st.resolve(f).is_some_and(|ft| self.direct_has_x(&ft, target, depth + 1, raw)))
            }
            RTy::Res(x) | RTy::Opt(x) => self.direct_has_x(x, target, depth + 1, raw),
            _ => false,
        }
    }

    /// هل يحوي التعداد نفسه مباشرةً (فيُغلَّف بـRc)؟
    fn enum_cyclic(&self, e: usize) -> bool {
        self.enm_fty.iter().filter(|((x, _), _)| *x == e).any(|(_, &f)| self.st.resolve(f).is_some_and(|ft| self.direct_has_x(&ft, (true, e), 0, true)))
    }

    pub fn compute_boxed(&self) {
        let set: HashSet<usize> = (0..self.enums.len()).filter(|&e| self.enum_cyclic(e)).collect();
        BOXED.with(|b| *b.borrow_mut() = set);
    }

    fn deep_ok(&self, t: &RTy, seen: &mut Vec<usize>) -> bool {
        match t {
            RTy::List(e) => self.deep_ok(e, seen),
            RTy::Dict(k, v) => self.deep_ok(k, seen) && self.deep_ok(v, seen),
            RTy::Res(e) | RTy::Opt(e) => self.deep_ok(e, seen),
            RTy::Rec(id) => {
                if seen.contains(id) {
                    return true;
                }
                seen.push(*id);
                self.rec_ft[*id].iter().all(|&f| match self.st.resolve(f) {
                    Some(ft) => ft != RTy::Unit && !self.direct_has(&ft, (false, *id), 0) && self.deep_ok(&ft, seen),
                    None => false,
                })
            }
            RTy::Enm(id) => {
                if seen.contains(&(1000000 + *id)) {
                    return true;
                }
                seen.push(1000000 + *id);
                self.enm_fty.iter().filter(|((e, _), _)| e == id).all(|(_, &f)| match self.st.resolve(f) {
                    Some(ft) => ft != RTy::Unit && self.deep_ok(&ft, seen),
                    None => false,
                })
            }
            _ => true,
        }
    }

    fn unify(&mut self, a: usize, b: usize, sp: Span) -> R<()> {
        self.st.unify(a, b).map_err(|m| Flex { reason: m, span: sp })
    }

    fn infer_fn(&mut self, i: usize, prog: &'a Program) -> R<()> {
        self.scopes.clear();
        if let Some(d) = self.fns[i].def {
            let mut sc = HashMap::new();
            if d.mutating && d.params.is_empty() {
                return fl(concat!("دالة «", w!(kw.modify), "» بلا معامل"), d.span);
            }
            if d.ret.is_some() {
                return fl("نوع ناتج معلَن", d.span);
            }
            if !d.requires.is_empty() || !d.ensures.is_empty() {
                return fl("شروط الدالة (يشترط/يضمن)", d.span);
            }
            for (k, p) in d.params.iter().enumerate() {
                if let Some(df) = &p.default {
                    if !is_const_expr(df) {
                        return fl("معامل بقيمة افتراضية غير ثابتة", d.span);
                    }
                    let dt = self.expr(df)?;
                    let pt = self.fns[i].params[k];
                    self.unify(pt, dt, df.span)?;
                }
                sc.insert(p.name.name.clone(), self.fns[i].params[k]);
            }
            if let Some(rid) = self.fns[i].recv_rid {
                let rt = self.st.rec(rid);
                let p0 = self.fns[i].params[0];
                self.unify(p0, rt, d.span)?;
            }
            self.scopes.push(sc);
            self.block(&d.body)?;
            let hv = self.fns[i].has_value_ret;
            if hv {
                if !always_returns(&d.body) {
                    return fl("بعض المسارات لا ترجع قيمة", d.span);
                }
            } else {
                let u = self.st.prim(Prim::Unit);
                let r = self.fns[i].ret;
                self.unify(r, u, d.span)?;
            }
        } else {
            self.scopes.push(HashMap::new());
            let stmts: Vec<&Stmt> = prog.stmts.iter().filter(|s| !matches!(s.kind, StmtKind::Fn(_))).collect();
            for s in stmts {
                self.stmt(s)?;
            }
            let u = self.st.prim(Prim::Unit);
            let r = self.fns[i].ret;
            self.unify(r, u, Span::default())?;
        }
        Ok(())
    }

    fn block(&mut self, b: &'a [Stmt]) -> R<()> {
        self.scopes.push(HashMap::new());
        let r = (|| {
            for s in b {
                self.stmt(s)?;
            }
            Ok(())
        })();
        self.scopes.pop();
        r
    }

    fn lookup(&mut self, id: &Ident) -> R<usize> {
        for sc in self.scopes.iter().rev() {
            if let Some(&t) = sc.get(&id.name) {
                return Ok(t);
            }
        }
        if !self.fns[self.cur].is_main && self.globals.contains(&id.name) {
            return fl(format!("دالة تقرأ متغيرًا عامًا «{}»", id.name), id.span);
        }
        if self.fn_idx.contains_key(&id.name) {
            return fl(format!("دالة «{}» تُستعمل كقيمة", id.name), id.span);
        }
        if id.name == w!(variant.none) {
            let t = self.st.fresh();
            self.checks.push((t, Need::Known, id.span));
            return Ok(self.st.opt(t));
        }
        if let Some(c) = self.variant_owner.get(&id.name) {
            if c.len() == 1 && self.enums[c[0].0].variants[c[0].1].1.is_empty() {
                return Ok(self.st.enm(c[0].0));
            }
        }
        fl(format!("اسم غير معروف أو غير مدعوم «{}»", id.name), id.span)
    }

    fn stmt(&mut self, s: &'a Stmt) -> R<()> {
        match &s.kind {
            StmtKind::Bind { name, value, .. } => {
                let t = self.expr(value)?;
                self.checks.push((t, Need::Known, s.span));
                self.scopes.last_mut().unwrap().insert(name.name.clone(), t);
                Ok(())
            }
            StmtKind::Assign { target, op, value } => {
                if *op != AssignOp::Set {
                    return fl("إسناد مركب", s.span);
                }
                let lt = match &target.kind {
                    ExprKind::Name(id) if self.const_names.contains(&id.name) => return fl(concat!("تعديل «", w!(kw.const), "»"), s.span),
                    ExprKind::Name(id) => self.lookup(id)?,
                    ExprKind::Call { .. } if self.is_place(target) => self.expr(target)?,
                    _ => return fl("إسناد إلى حقل/عنصر غير اسم", s.span),
                };
                let vt = self.expr(value)?;
                self.unify(lt, vt, s.span)
            }
            StmtKind::Expr(e) => {
                self.expr(e)?;
                Ok(())
            }
            StmtKind::If { branches, else_block } => {
                for (c, b) in branches {
                    let ct = self.expr(c)?;
                    let bt = self.st.prim(Prim::Bool);
                    self.unify(ct, bt, c.span)?;
                    self.block(b)?;
                }
                if let Some(b) = else_block {
                    self.block(b)?;
                }
                Ok(())
            }
            StmtKind::While { cond, body, .. } => {
                let ct = self.expr(cond)?;
                let bt = self.st.prim(Prim::Bool);
                self.unify(ct, bt, cond.span)?;
                self.block(body)
            }
            StmtKind::For { var, iter, body, .. } => {
                let vt;
                if let ExprKind::Call { callee, args } = &iter.kind {
                    if let ExprKind::Name(n) = &callee.kind {
                        if self.rng_range.contains(&n.name) {
                            let it = self.st.prim(Prim::Int);
                            for a in args {
                                let at = self.expr(&a.value)?;
                                if self.st.prim_of(at) == Some(Prim::Num) {
                                    // حدّ نطاق من عدد مختلط (مثل `2 ^ ن`): يُحوَّل وقت التشغيل إلى صحيح، والعشري X002 كما في نهج
                                    self.checks.push((at, Need::Num, a.value.span));
                                    continue;
                                }
                                self.unify(at, it, a.value.span)?;
                                self.checks.push((at, Need::NoNum, a.value.span));
                            }
                            self.etypes.insert(key(iter), it);
                            vt = it;
                            return self.for_body(var, vt, body);
                        }
                    }
                }
                let lt = self.expr(iter)?;
                let el = match self.st.shape(lt) {
                    Shape::Dict(k, _) => k,
                    _ => {
                        let el = self.st.fresh();
                        let l = self.st.list(el);
                        self.unify(lt, l, iter.span)?;
                        self.checks.push((el, Need::PrimElem, iter.span));
                        el
                    }
                };
                self.for_body(var, el, body)
            }
            StmtKind::Break | StmtKind::Continue => Ok(()),
            StmtKind::Return(v) => {
                if self.fns[self.cur].is_main {
                    return fl(concat!("«", w!(kw.return), "» في المستوى الأعلى"), s.span);
                }
                let r = self.fns[self.cur].ret;
                match v {
                    Some(e) => {
                        let t = self.expr(e)?;
                        self.fns[self.cur].has_value_ret = true;
                        self.unify(r, t, s.span)
                    }
                    None => {
                        let u = self.st.prim(Prim::Unit);
                        self.unify(r, u, s.span)
                    }
                }
            }
            StmtKind::Fn(_) => fl("دالة داخل دالة", s.span),
            StmtKind::Type(t) => {
                if self.fns[self.cur].is_main && self.rec_idx.contains_key(&t.name.name) {
                    Ok(())
                } else {
                    fl("نوع/سجل مخصص (بطرق أو وراثة أو داخل دالة)", s.span)
                }
            }
            StmtKind::Enum(_) => {
                if self.fns[self.cur].is_main {
                    Ok(())
                } else {
                    fl("تعداد داخل دالة", s.span)
                }
            }
            StmtKind::Match { scrutinee, arms } => self.match_stmt(scrutinee, arms, s.span),
            StmtKind::Use { .. } => fl(concat!("«", w!(kw.use), "» (وحدة)"), s.span),
            StmtKind::Test { .. } | StmtKind::Law(_) | StmtKind::Example(_) => Ok(()),
        }
    }

    fn for_body(&mut self, var: &Ident, vt: usize, body: &'a [Stmt]) -> R<()> {
        self.scopes.push(HashMap::new());
        self.scopes.last_mut().unwrap().insert(var.name.clone(), vt);
        let r = (|| {
            for s in body {
                self.stmt(s)?;
            }
            Ok(())
        })();
        self.scopes.pop();
        r
    }

    fn expr(&mut self, e: &'a Expr) -> R<usize> {
        let t = self.expr_inner(e)?;
        self.etypes.insert(key(e), t);
        Ok(t)
    }

    fn expr_inner(&mut self, e: &'a Expr) -> R<usize> {
        let sp = e.span;
        match &e.kind {
            ExprKind::Int(_) => Ok(self.st.prim(Prim::Int)),
            ExprKind::BigInt(_) => fl("عدد أكبر من i64", sp),
            ExprKind::Float(_) => Ok(self.st.prim(Prim::Float)),
            ExprKind::Bool(_) => Ok(self.st.prim(Prim::Bool)),
            ExprKind::Str(parts) => {
                for p in parts {
                    if let StrPart::Expr(x) = p {
                        let t = self.expr(x)?;
                        self.checks.push((t, Need::Display, x.span));
                    }
                }
                Ok(self.st.prim(Prim::Str))
            }
            ExprKind::Name(id) => self.lookup(id),
            ExprKind::List(items) => {
                let el = self.st.fresh();
                for it in items {
                    let t = self.expr(it)?;
                    self.unify(el, t, it.span)?;
                }
                self.checks.push((el, Need::PrimElem, sp));
                Ok(self.st.list(el))
            }
            ExprKind::Dict(items) => {
                let (k, v) = (self.st.fresh(), self.st.fresh());
                for (ke, ve) in items {
                    let kt = self.expr(ke)?;
                    self.unify(k, kt, ke.span)?;
                    let vt = self.expr(ve)?;
                    self.unify(v, vt, ve.span)?;
                }
                self.checks.push((k, Need::DictKey, sp));
                self.checks.push((v, Need::PrimElem, sp));
                Ok(self.st.dict(k, v))
            }
            ExprKind::Field { .. } | ExprKind::Index { .. } => fl("حقل/فهرس غير مدعوم", sp),
            ExprKind::Try(x) => {
                let t = self.expr(x)?;
                let ret = self.fns[self.cur].ret;
                let is_main = self.fns[self.cur].is_main;
                match self.st.shape(t) {
                    Shape::Res(v) => {
                        if !is_main {
                            let u = self.st.fresh();
                            let r = self.st.res(u);
                            self.unify(ret, r, sp)?;
                            self.fns[self.cur].has_value_ret = true;
                        }
                        Ok(v)
                    }
                    Shape::Opt(v) => {
                        if !is_main {
                            let u = self.st.fresh();
                            let r = self.st.opt(u);
                            self.unify(ret, r, sp)?;
                            self.fns[self.cur].has_value_ret = true;
                        }
                        Ok(v)
                    }
                    _ => fl(concat!("«", w!(kw.try), "» على نوع غير معلوم"), sp),
                }
            }
            ExprKind::Lambda { .. } => fl("دالة مجهولة (lambda)", sp),
            ExprKind::Unary { op, expr } => {
                let t = self.expr(expr)?;
                match op {
                    UnaryOp::Neg => {
                        self.checks.push((t, Need::Num, sp));
                        Ok(t)
                    }
                    UnaryOp::Not => {
                        let b = self.st.prim(Prim::Bool);
                        self.unify(t, b, sp)?;
                        Ok(b)
                    }
                }
            }
            ExprKind::Cond { cond, then, other } => {
                let c = self.expr(cond)?;
                let b = self.st.prim(Prim::Bool);
                self.unify(c, b, cond.span)?;
                let a = self.expr(then)?;
                let o = self.expr(other)?;
                self.unify(a, o, sp)?;
                Ok(a)
            }
            ExprKind::Binary { op, left, right } => {
                let lt = self.expr(left)?;
                let rt = self.expr(right)?;
                self.binary(*op, lt, rt, right, sp)
            }
            ExprKind::Call { callee, args } => self.call(callee, args, sp),
        }
    }

    fn binary(&mut self, op: BinOp, lt: usize, rt: usize, right: &Expr, sp: Span) -> R<usize> {
        use BinOp::*;
        match op {
            And | Or => {
                let b = self.st.prim(Prim::Bool);
                self.unify(lt, b, sp)?;
                self.unify(rt, b, sp)?;
                Ok(b)
            }
            Eq | NotEq | Lt | LtEq | Gt | GtEq => {
                let (a, b) = (self.st.prim_of(lt), self.st.prim_of(rt));
                let mixed = matches!((a, b), (Some(Prim::Int), Some(Prim::Float)) | (Some(Prim::Float), Some(Prim::Int)));
                if !mixed {
                    self.unify(lt, rt, sp)?;
                }
                if matches!(self.st.prim_of(lt), Some(Prim::Num)) {
                    self.checks.push((rt, Need::Known, sp));
                }
                let need = if matches!(op, Eq | NotEq) { Need::Known } else { Need::Ord };
                self.checks.push((lt, need, sp));
                Ok(self.st.prim(Prim::Bool))
            }
            In => {
                match self.st.shape(rt) {
                    Shape::Prim(Prim::Str) => {
                        let s = self.st.prim(Prim::Str);
                        self.unify(lt, s, sp)?;
                    }
                    Shape::Dict(k, _) => {
                        self.unify(lt, k, sp)?;
                    }
                    _ => {
                        let el = self.st.fresh();
                        let l = self.st.list(el);
                        self.unify(rt, l, sp)?;
                        self.unify(lt, el, sp)?;
                        self.checks.push((el, Need::PrimElem, sp));
                    }
                }
                Ok(self.st.prim(Prim::Bool))
            }
            Add | Sub | Mul | Div | IntDiv | Mod | Pow => {
                let nonconst_pow = op == Pow && !matches!(right.kind, ExprKind::Int(n) if n >= 0);
                let kind: u8 = if op == Div { 1 } else if nonconst_pow { 2 } else { 0 };
                let (a, b) = (self.st.prim_of(lt), self.st.prim_of(rt));
                let need = if op == Add { Need::NumOrStr } else { Need::Num };
                let res = match (a, b) {
                    (Some(x), Some(y)) => match (x, y) {
                        (Prim::Int, Prim::Int) => self.st.prim(match kind { 1 => Prim::Float, 2 => Prim::Num, _ => Prim::Int }),
                        (Prim::Num, Prim::Int | Prim::Float | Prim::Num) | (Prim::Int | Prim::Float, Prim::Num) => self.st.prim(Prim::Num),
                        (Prim::Float, Prim::Float) | (Prim::Int, Prim::Float) | (Prim::Float, Prim::Int) => self.st.prim(Prim::Float),
                        (Prim::Str, Prim::Str) if op == Add => self.st.prim(Prim::Str),
                        _ => return fl(format!("تعارض أنواع في العملية: {} و{}", self.st.name(lt), self.st.name(rt)), sp),
                    },
                    (Some(x), None) | (None, Some(x)) => {
                        // طرف معلوم وطرف مجهول: نوحّدهما (نفترض تجانس الأنواع)
                        self.unify(lt, rt, sp)?;
                        if x == Prim::Bool {
                            return fl("حساب على منطقي", sp);
                        } else if x == Prim::Num {
                            self.st.prim(Prim::Num)
                        } else if kind != 0 {
                            let v = self.st.fresh();
                            self.pending.push((lt, rt, v, kind));
                            v
                        } else {
                            self.st.find(lt)
                        }
                    }
                    (None, None) => {
                        self.unify(lt, rt, sp)?;
                        self.checks.push((lt, need, sp));
                        if kind != 0 {
                            let v = self.st.fresh();
                            self.pending.push((lt, rt, v, kind));
                            v
                        } else {
                            lt
                        }
                    }
                };
                self.checks.push((lt, need, sp));
                self.checks.push((rt, need, sp));
                self.checks.push((lt, Need::Bin(rt, res, kind), sp));
                if matches!(self.st.prim_of(res), Some(Prim::Int | Prim::Float | Prim::Num)) {
                    self.pending.push((lt, rt, res, kind));
                }
                Ok(res)
            }
        }
    }

    fn is_place(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Name(id) => !self.const_names.contains(&id.name),
            ExprKind::Call { callee, args } => {
                matches!(&callee.kind, ExprKind::Name(f) if self.field_owners.contains_key(&f.name) && !self.fn_idx.contains_key(&f.name))
                    && args.len() == 1
                    && args[0].name.is_none()
                    && self.is_place(&args[0].value)
            }
            _ => false,
        }
    }

    fn construct_variant(&mut self, eid: usize, vi: usize, args: &'a [Arg], sp: Span) -> R<usize> {
        let fields = self.enums[eid].variants[vi].1.clone();
        let nf = fields.len();
        let mut seen = vec![false; nf];
        let mut pos = 0usize;
        for a in args {
            let k = match &a.name {
                None => {
                    while pos < nf && seen[pos] {
                        pos += 1;
                    }
                    if pos >= nf {
                        return fl("وسائط زائدة في بناء المتغير", sp);
                    }
                    pos
                }
                Some(n) => match fields.iter().position(|f| *f == n.name) {
                    Some(k) => k,
                    None => return fl("حقل غير معروف في بناء المتغير", sp),
                },
            };
            if seen[k] {
                return fl("حقل مكرر", sp);
            }
            seen[k] = true;
            let t = self.expr(&a.value)?;
            let ft = self.enm_fty[&(eid, fields[k].clone())];
            self.unify(ft, t, a.value.span)?;
            self.checks.push((t, Need::PrimElem, a.value.span));
        }
        if seen.iter().any(|x| !x) {
            return fl("حقل بلا قيمة في بناء المتغير", sp);
        }
        Ok(self.st.enm(eid))
    }

    fn match_stmt(&mut self, scrut: &'a Expr, arms: &'a [MatchArm], sp: Span) -> R<()> {
        let st = self.expr(scrut)?;
        for arm in arms {
            let mut sc: HashMap<String, usize> = HashMap::new();
            match &arm.pattern {
                Pattern::Wildcard(_) => {}
                Pattern::Int(..) => {
                    let t = self.st.prim(Prim::Int);
                    self.unify(st, t, arm.span)?;
                    self.checks.push((st, Need::NoNum, arm.span));
                }
                Pattern::Str(..) => {
                    let t = self.st.prim(Prim::Str);
                    self.unify(st, t, arm.span)?;
                }
                Pattern::Bool(..) => {
                    let t = self.st.prim(Prim::Bool);
                    self.unify(st, t, arm.span)?;
                }
                Pattern::Float(..) => {
                    let t = self.st.prim(Prim::Float);
                    self.unify(st, t, arm.span)?;
                }
                Pattern::Name(id) if id.name == w!(variant.none) => {
                    let u = self.st.fresh();
                    let o = self.st.opt(u);
                    self.unify(st, o, arm.span)?;
                }
                Pattern::Ctor { path, args, .. } if path.len() == 1 && matches!(path[0].name.as_str(), w!(kw.success) | w!(kw.fail) | w!(variant.some)) && !self.variant_owner.contains_key(&path[0].name) => {
                    let [pa] = &args[..] else { return fl("نمط بحمولة واحدة", arm.span) };
                    let payload = match path[0].name.as_str() {
                        w!(kw.success) => {
                            let u = self.st.fresh();
                            let r = self.st.res(u);
                            self.unify(st, r, arm.span)?;
                            u
                        }
                        w!(variant.some) => {
                            let u = self.st.fresh();
                            let r = self.st.opt(u);
                            self.unify(st, r, arm.span)?;
                            u
                        }
                        _ => {
                            let u = self.st.fresh();
                            let r = self.st.res(u);
                            self.unify(st, r, arm.span)?;
                            self.st.prim(Prim::Err)
                        }
                    };
                    match pa {
                        Pattern::Name(id) if id.name != "_" => {
                            sc.insert(id.name.clone(), payload);
                        }
                        Pattern::Wildcard(_) | Pattern::Name(_) => {}
                        _ => return fl("نمط فرعي غير مدعوم", arm.span),
                    }
                }
                Pattern::Name(id) => {
                    if id.name == "_" {
                    } else if let Some(c) = self.variant_owner.get(&id.name).cloned() {
                        if c.len() != 1 {
                            return fl("اسم متغير في أكثر من تعداد", arm.span);
                        }
                        let e = self.st.enm(c[0].0);
                        self.unify(st, e, arm.span)?;
                    } else {
                        sc.insert(id.name.clone(), st);
                    }
                }
                Pattern::Ctor { path, args, .. } => {
                    if path.len() != 1 {
                        return fl("نمط بمسار مركب", arm.span);
                    }
                    let Some(c) = self.variant_owner.get(&path[0].name).cloned() else { return fl("نمط متغير غير معروف (نتيجة/خيار؟)", arm.span) };
                    if c.len() != 1 {
                        return fl("اسم متغير في أكثر من تعداد", arm.span);
                    }
                    let (eid, vi) = c[0];
                    let e = self.st.enm(eid);
                    self.unify(st, e, arm.span)?;
                    let fields = self.enums[eid].variants[vi].1.clone();
                    if args.len() == fields.len() {
                        for (pa, f) in args.iter().zip(&fields) {
                            let ft = self.enm_fty[&(eid, f.clone())];
                            match pa {
                                Pattern::Name(id) if id.name != "_" => {
                                    sc.insert(id.name.clone(), ft);
                                }
                                Pattern::Wildcard(_) | Pattern::Name(_) => {}
                                _ => return fl("نمط فرعي غير مدعوم", arm.span),
                            }
                        }
                    } else if args.len() == 1 {
                        match &args[0] {
                            Pattern::Name(id) if id.name != "_" => {
                                sc.insert(id.name.clone(), st);
                            }
                            Pattern::Wildcard(_) | Pattern::Name(_) => {}
                            _ => return fl("نمط فرعي غير مدعوم", arm.span),
                        }
                    } else {
                        return fl("عدد أنماط غير مطابق", arm.span);
                    }
                }
                _ => return fl("نمط غير مدعوم", arm.span),
            }
            self.scopes.push(sc);
            let r = self.block(&arm.body);
            self.scopes.pop();
            r?;
        }
        let _ = sp;
        self.checks.push((st, Need::Known, sp));
        Ok(())
    }

    fn construct(&mut self, rid: usize, args: &'a [Arg], sp: Span) -> R<usize> {
        let nf = self.recs[rid].fields.len();
        let mut seen = vec![false; nf];
        let mut pos = 0usize;
        for a in args {
            let k = match &a.name {
                None => {
                    while pos < nf && seen[pos] {
                        pos += 1;
                    }
                    if pos >= nf {
                        return fl("وسائط زائدة في بناء السجل", sp);
                    }
                    pos
                }
                Some(n) => match self.recs[rid].fields.iter().position(|f| *f == n.name) {
                    Some(k) => k,
                    None => return fl("حقل غير معروف في بناء السجل", sp),
                },
            };
            if seen[k] {
                return fl("حقل مكرر في بناء السجل", sp);
            }
            seen[k] = true;
            let t = self.expr(&a.value)?;
            let ft = self.rec_ft[rid][k];
            self.unify(ft, t, a.value.span)?;
            self.checks.push((t, Need::PrimElem, a.value.span));
        }
        for k in 0..nf {
            if !seen[k] && self.recs[rid].defaults[k].is_none() {
                return fl("حقل بلا قيمة في بناء السجل", sp);
            }
        }
        Ok(self.st.rec(rid))
    }

    pub fn map_args(&self, d: &FnDef, args: &[Arg]) -> Option<Vec<usize>> {
        // يعيد: لكل وسيط، رقم المعامل الذي يقابله
        let mut out = vec![];
        let mut used = vec![false; d.params.len()];
        let mut next = 0usize;
        for a in args {
            let k = match &a.name {
                None => {
                    while next < used.len() && used[next] {
                        next += 1;
                    }
                    // الوسيط بلا حرف جر لا يقابل إلا معاملًا بلا حرف جر (وإلا X008 في نهج)
                    if next < d.params.len() && d.params[next].prep.is_some() {
                        return None;
                    }
                    next
                }
                Some(n) => match d.params.iter().position(|p| p.prep.as_deref().map(normalize_ident).as_deref() == Some(n.name.as_str())) {
                    Some(k) => k,
                    None => return None,
                },
            };
            if k >= used.len() || used[k] {
                return None;
            }
            used[k] = true;
            out.push(k);
        }
        if used.iter().enumerate().all(|(k, &u)| u || d.params[k].default.is_some()) { Some(out) } else { None }
    }

    fn call_user(&mut self, fi: usize, args: &'a [Arg], sp: Span) -> R<usize> {
        if let Some(fx) = &self.fns[fi].flex {
            return fl(format!("يستدعي دالة مرنة «{}» ← {}", self.fns[fi].name, fx.reason), sp);
        }
        let d = self.fns[fi].def.unwrap();
        let Some(map) = self.map_args(d, args) else { return fl(format!("وسائط الاستدعاء «{}» لا تطابق المعاملات", self.fns[fi].name), sp) };
        for (a, &k) in args.iter().zip(&map) {
            if d.mutating && k == 0 && !self.is_place(&a.value) {
                return fl(concat!("«", w!(kw.modify), "» على غير متغير"), sp);
            }
            let t = self.expr(&a.value)?;
            let p = self.fns[fi].params[k];
            self.unify(p, t, a.value.span)?;
        }
        Ok(self.fns[fi].ret)
    }

    pub fn method_of(&self, name: &str, t0: Shape) -> Option<usize> {
        let cands = self.method_idx.get(name)?;
        match t0 {
            Shape::Rec(id) => cands.iter().find(|(r, _)| *r == id).map(|&(_, fi)| fi),
            _ => None,
        }
    }

    fn call(&mut self, callee: &'a Expr, args: &'a [Arg], sp: Span) -> R<usize> {
        let ExprKind::Name(f) = &callee.kind else { return fl("استدعاء غير اسم دالة", sp) };
        if self.scopes.iter().any(|sc| sc.contains_key(&f.name)) {
            return fl(format!("استدعاء متغير «{}» كدالة (X009)", f.name), sp);
        }
        if let Some(&fi) = self.fn_idx.get(&f.name) {
            return self.call_user(fi, args, sp);
        }
        if let Some(cands) = self.method_idx.get(&f.name).cloned() {
            if !args.is_empty() && args[0].name.is_none() {
                let t0 = self.expr(&args[0].value)?;
                let sh = self.st.shape(t0);
                if let Some(fi) = self.method_of(&f.name, sh) {
                    return self.call_user(fi, args, sp);
                }
                if matches!(sh, Shape::Var) && cands.len() == 1 {
                    let rt = self.st.rec(cands[0].0);
                    self.unify(t0, rt, sp)?;
                    return self.call_user(cands[0].1, args, sp);
                }
            }
        }
        if matches!(f.name.as_str(), w!(kw.success) | w!(kw.fail) | w!(variant.some)) && !self.rec_idx.contains_key(&f.name) && !self.variant_owner.contains_key(&f.name) {
            let [a] = &args[..] else { return fl(concat!("«", w!(kw.success), "/", w!(kw.fail), "/", w!(variant.some), "» بوسيط واحد"), sp) };
            if a.name.is_some() {
                return fl(concat!("«", w!(kw.success), "/", w!(kw.fail), "/", w!(variant.some), "» بوسيط مسمّى"), sp);
            }
            let t = self.expr(&a.value)?;
            return match f.name.as_str() {
                w!(kw.success) => {
                    self.checks.push((t, Need::PrimElem, sp));
                    Ok(self.st.res(t))
                }
                w!(variant.some) => {
                    self.checks.push((t, Need::PrimElem, sp));
                    Ok(self.st.opt(t))
                }
                _ => {
                    if self.st.prim_of(t) != Some(Prim::Err) {
                        self.checks.push((t, Need::Display, sp));
                    }
                    let v = self.st.fresh();
                    self.checks.push((v, Need::Known, sp));
                    Ok(self.st.res(v))
                }
            };
        }
        if let Some(&rid) = self.rec_idx.get(&f.name) {
            return self.construct(rid, args, sp);
        }
        if let Some(c) = self.variant_owner.get(&f.name).cloned() {
            if c.len() == 1 {
                return self.construct_variant(c[0].0, c[0].1, args, sp);
            }
        }
        if let Some(owners) = self.enm_field_owner.get(&f.name).cloned() {
            if args.len() == 1 && args[0].name.is_none() {
                let t = self.expr(&args[0].value)?;
                if let Shape::Enm(id) = self.st.shape(t) {
                    if owners.contains(&id) {
                        return Ok(self.enm_fty[&(id, f.name.clone())]);
                    }
                }
            }
        }
        if self.bad_types.contains(&f.name) {
            return fl(format!("نوع «{}» غير مدعوم (طرق أو وراثة)", f.name), sp);
        }
        if let Some(owners) = self.field_owners.get(&f.name).cloned() {
            if args.len() == 1 && args[0].name.is_none() {
                let canon0 = normalize_ident(crate::words::canon(&f.name));
                let is_builtin = self.builtins.contains_key(&f.name) || self.builtins.contains_key(&canon0);
                let t = self.expr(&args[0].value)?;
                match self.st.shape(t) {
                    Shape::Rec(id) => {
                        if let Some(&(_, k)) = owners.iter().find(|(r, _)| *r == id) {
                            return Ok(self.rec_ft[id][k]);
                        }
                        if !is_builtin {
                            return fl(format!("حقل «{}» ليس في هذا النوع", f.name), sp);
                        }
                    }
                    Shape::Var if !is_builtin && owners.len() == 1 => {
                        let (id, k) = owners[0];
                        let rt = self.st.rec(id);
                        self.unify(t, rt, sp)?;
                        return Ok(self.rec_ft[id][k]);
                    }
                    _ => {}
                }
            }
        }
        // إن كان اسم المستخدم ظلّلته متغيرات فهو ليس دالة
        let canon = normalize_ident(crate::words::canon(&f.name));
        let b = self.builtins.get(&f.name).or_else(|| self.builtins.get(&canon)).copied();
        let Some(b) = b else { return fl(format!("دالة مدمجة/غير معروفة غير مدعومة «{}»", f.name), sp) };
        let pos: Vec<&'a Expr> = args.iter().map(|a| &a.value).collect();
        match b {
            B::Say => {
                for a in &pos {
                    let t = self.expr(a)?;
                    self.checks.push((t, Need::Display, a.span));
                }
                Ok(self.st.prim(Prim::Unit))
            }
            B::Append => {
                if args.len() != 2 {
                    return fl(concat!("«", w!(fn.append), "» بوسائط غير متوقعة"), sp);
                }
                let (lst, item) = match (&args[0].name, &args[1].name) {
                    (None, Some(_)) => (&args[1].value, &args[0].value),
                    (Some(_), None) => (&args[0].value, &args[1].value),
                    _ => return fl(concat!("«", w!(fn.append), "» بوسائط غير متوقعة"), sp),
                };
                let lt = self.expr(lst)?;
                let it = self.expr(item)?;
                let l = self.st.list(it);
                self.unify(lt, l, sp)?;
                self.checks.push((it, Need::PrimElem, sp));
                if !self.is_place(lst) {
                    return fl(concat!("«", w!(fn.append), "» إلى غير متغير"), sp);
                }
                Ok(self.st.prim(Prim::Unit))
            }
            B::Len => {
                let [a] = pos[..] else { return fl(concat!("«", w!(fn.len), "» بوسائط غير متوقعة"), sp) };
                let t = self.expr(a)?;
                match self.st.shape(t) {
                    Shape::Prim(Prim::Str) | Shape::Dict(..) => {}
                    _ => {
                        let el = self.st.fresh();
                        let l = self.st.list(el);
                        self.unify(t, l, sp)?;
                        self.checks.push((el, Need::PrimElem, sp));
                    }
                }
                Ok(self.st.prim(Prim::Int))
            }
            B::Sum => {
                let [a] = pos[..] else { return fl(concat!("«", w!(fn.sum), "» بوسائط غير متوقعة"), sp) };
                let t = self.expr(a)?;
                let el = self.st.fresh();
                let l = self.st.list(el);
                self.unify(t, l, sp)?;
                self.checks.push((el, Need::Num, sp));
                Ok(el)
            }
            B::Abs => {
                let [a] = pos[..] else { return fl(concat!("«", w!(fn.abs), "» بوسائط غير متوقعة"), sp) };
                let t = self.expr(a)?;
                self.checks.push((t, Need::Num, sp));
                Ok(t)
            }
            B::Sqrt | B::ToFloat => {
                let [a] = pos[..] else { return fl("بوسائط غير متوقعة", sp) };
                let t = self.expr(a)?;
                self.checks.push((t, Need::Num, sp));
                Ok(self.st.prim(Prim::Float))
            }
            B::ToText => {
                let [a] = pos[..] else { return fl(concat!("«", w!(fn.text), "» بوسائط غير متوقعة"), sp) };
                let t = self.expr(a)?;
                self.checks.push((t, Need::Display, sp));
                Ok(self.st.prim(Prim::Str))
            }
            B::Max | B::Min => {
                if let [a] = pos[..] {
                    let t = self.expr(a)?;
                    let el = self.st.fresh();
                    let l = self.st.list(el);
                    self.unify(t, l, sp)?;
                    self.checks.push((el, Need::Num, sp));
                    return Ok(el);
                }
                if pos.len() < 2 {
                    return fl(concat!("«", w!(fn.max), "/", w!(fn.min), "» بغير وسيطين"), sp);
                }
                let t0 = self.expr(pos[0])?;
                for a in &pos[1..] {
                    let t = self.expr(a)?;
                    self.unify(t0, t, sp)?;
                }
                self.checks.push((t0, Need::Num, sp));
                Ok(t0)
            }
            B::Item => {
                let (n, src) = match (&args[..], args.len()) {
                    ([a, c], 2) if a.name.is_none() && c.name.is_some() => (&a.value, &c.value),
                    _ => return fl(concat!("«", w!(fn.item), "» بوسائط غير متوقعة"), sp),
                };
                let (tn, ts) = (self.expr(n)?, self.expr(src)?);
                let ii = self.st.prim(Prim::Int);
                self.unify(tn, ii, sp)?;
                self.checks.push((tn, Need::NoNum, sp));
                if self.st.prim_of(ts) == Some(Prim::Str) {
                    return Ok(self.st.prim(Prim::Str));
                }
                let el = self.st.fresh();
                let ls = self.st.list(el);
                self.unify(ts, ls, sp)?;
                self.checks.push((el, Need::PrimElem, sp));
                Ok(el)
            }
            B::Map => {
                let (f, src) = match (&args[..], args.len()) {
                    ([a, c], 2) if a.name.is_none() && c.name.is_some() => (&a.value, &c.value),
                    _ => return fl(concat!("«", w!(fn.map), "» بوسائط غير متوقعة"), sp),
                };
                let ts = self.expr(src)?;
                let el = self.st.fresh();
                let ls = self.st.list(el);
                self.unify(ts, ls, sp)?;
                self.checks.push((el, Need::PrimElem, sp));
                let rt = match &f.kind {
                    ExprKind::Name(n) if self.fn_idx.contains_key(&n.name) => {
                        let fi = self.fn_idx[&n.name];
                        if let Some(fx) = &self.fns[fi].flex {
                            return fl(format!("يطبّق دالة مرنة «{}» ← {}", n.name, fx.reason), sp);
                        }
                        let d = self.fns[fi].def.unwrap();
                        if d.params.len() != 1 || d.mutating || d.params[0].default.is_some() {
                            return fl(concat!("«", w!(fn.map), "» بدالة غير أحادية"), sp);
                        }
                        let p = self.fns[fi].params[0];
                        self.unify(p, el, sp)?;
                        self.fns[fi].ret
                    }
                    ExprKind::Lambda { params, body } if params.len() == 1 => {
                        let mut sc = HashMap::new();
                        sc.insert(params[0].name.clone(), el);
                        self.scopes.push(sc);
                        let bt = self.expr(body)?;
                        self.scopes.pop();
                        bt
                    }
                    _ => return fl(concat!("«", w!(fn.map), "» بدالة غير مدعومة"), sp),
                };
                self.checks.push((rt, Need::PrimElem, sp));
                Ok(self.st.list(rt))
            }
            B::Sort | B::Reverse => {
                let [a] = pos[..] else { return fl(concat!("«", w!(fn.sort), "/", w!(fn.reverse), "» بوسائط غير متوقعة"), sp) };
                let t = self.expr(a)?;
                if !self.is_place(a) {
                    return fl(concat!("«", w!(fn.sort), "/", w!(fn.reverse), "» على غير متغير"), sp);
                }
                let el = self.st.fresh();
                let l = self.st.list(el);
                self.unify(t, l, sp)?;
                self.checks.push((el, if b == B::Sort { Need::Ord } else { Need::PrimElem }, sp));
                Ok(self.st.prim(Prim::Unit))
            }
            B::Sorted => {
                let [a] = pos[..] else { return fl(concat!("«", w!(fn.sorted), "» بوسائط غير متوقعة"), sp) };
                let t = self.expr(a)?;
                let el = self.st.fresh();
                let l = self.st.list(el);
                self.unify(t, l, sp)?;
                self.checks.push((el, Need::Ord, sp));
                Ok(t)
            }
            B::Reversed => {
                let [a] = pos[..] else { return fl(concat!("«", w!(fn.reversed), "» بوسائط غير متوقعة"), sp) };
                let t = self.expr(a)?;
                if self.st.prim_of(t) == Some(Prim::Str) {
                    return Ok(t);
                }
                let el = self.st.fresh();
                let l = self.st.list(el);
                self.unify(t, l, sp)?;
                self.checks.push((el, Need::PrimElem, sp));
                Ok(t)
            }
            B::Split => {
                let (s0, sep) = match (&args[..], args.len()) {
                    ([a, c], 2) if a.name.is_none() && c.name.is_some() => (&a.value, &c.value),
                    _ => return fl(concat!("«", w!(fn.split), "» بوسائط غير متوقعة"), sp),
                };
                for e in [s0, sep] {
                    let t = self.expr(e)?;
                    let st = self.st.prim(Prim::Str);
                    self.unify(t, st, sp)?;
                }
                let s2 = self.st.prim(Prim::Str);
                Ok(self.st.list(s2))
            }
            B::Join => {
                let (l0, sep) = match (&args[..], args.len()) {
                    ([a], 1) if a.name.is_none() => (&a.value, None),
                    ([a, c], 2) if a.name.is_none() && c.name.is_some() => (&a.value, Some(&c.value)),
                    _ => return fl(concat!("«", w!(fn.join), "» بوسائط غير متوقعة"), sp),
                };
                let tl = self.expr(l0)?;
                let el = self.st.fresh();
                let ls = self.st.list(el);
                self.unify(tl, ls, sp)?;
                self.checks.push((el, Need::Display, sp));
                if let Some(sep) = sep {
                    let t = self.expr(sep)?;
                    let st = self.st.prim(Prim::Str);
                    self.unify(t, st, sp)?;
                }
                Ok(self.st.prim(Prim::Str))
            }
            B::Trim | B::Lines => {
                let [a] = pos[..] else { return fl(concat!("«", w!(fn.trim), "/", w!(fn.lines), "» بوسائط غير متوقعة"), sp) };
                let t = self.expr(a)?;
                let st = self.st.prim(Prim::Str);
                self.unify(t, st, sp)?;
                if b == B::Trim {
                    Ok(self.st.prim(Prim::Str))
                } else {
                    let s2 = self.st.prim(Prim::Str);
                    Ok(self.st.list(s2))
                }
            }
            B::Round => {
                let (x, dg) = match args.len() {
                    1 => (&args[0].value, None),
                    2 if args[0].name.is_none() && args[1].name.is_some() => (&args[0].value, Some(&args[1].value)),
                    _ => return fl(concat!("«", w!(fn.round), "» بوسائط غير متوقعة"), sp),
                };
                let digits = match dg {
                    None => 0,
                    Some(e) => match const_int(e) {
                        Some(n) => n,
                        None => return fl(concat!("«", w!(fn.round), "» بخانات غير ثابتة"), sp),
                    },
                };
                let t = self.expr(x)?;
                if self.st.prim_of(t).is_none() {
                    let f = self.st.prim(Prim::Float);
                    self.unify(t, f, sp)?;
                }
                match self.st.prim_of(t) {
                    Some(Prim::Int) => Ok(self.st.prim(Prim::Int)),
                    Some(Prim::Float) => Ok(self.st.prim(if digits <= 0 { Prim::Int } else { Prim::Float })),
                    Some(Prim::Num) => Ok(self.st.prim(if digits <= 0 { Prim::Int } else { Prim::Num })),
                    _ => fl(concat!("«", w!(fn.round), "» على غير رقم"), sp),
                }
            }
            B::ToInt => {
                let [a] = pos[..] else { return fl(concat!("«", w!(fn.int), "» بوسائط غير متوقعة"), sp) };
                let t = self.expr(a)?;
                if self.st.prim_of(t).is_none() {
                    let f = self.st.prim(Prim::Float);
                    self.unify(t, f, sp)?;
                }
                match self.st.prim_of(t) {
                    Some(Prim::Int | Prim::Float | Prim::Num) => Ok(self.st.prim(Prim::Int)),
                    _ => fl(concat!("«", w!(fn.int), "» من نص أو منطقي (نتيجة)"), sp),
                }
            }
            B::Avg => {
                let [a] = pos[..] else { return fl(concat!("«", w!(fn.avg), "» بوسائط غير متوقعة"), sp) };
                let t = self.expr(a)?;
                let el = self.st.fresh();
                let l = self.st.list(el);
                self.unify(t, l, sp)?;
                self.checks.push((el, Need::Num, sp));
                Ok(self.st.prim(Prim::Float))
            }
            B::First | B::Last => {
                let [a] = pos[..] else { return fl(concat!("«", w!(fn.first), "/", w!(fn.last), "» بوسائط غير متوقعة"), sp) };
                let t = self.expr(a)?;
                if self.st.prim_of(t) == Some(Prim::Str) {
                    return Ok(self.st.prim(Prim::Str));
                }
                let el = self.st.fresh();
                let l = self.st.list(el);
                self.unify(t, l, sp)?;
                self.checks.push((el, Need::PrimElem, sp));
                Ok(el)
            }
            B::Contains => {
                let (c, x) = match (&args[..], args.len()) {
                    ([a, b], 2) if a.name.is_none() && b.name.is_some() => (&a.value, &b.value),
                    _ => return fl(concat!("«", w!(fn.contains), "» بوسائط غير متوقعة"), sp),
                };
                let (tc, tx) = (self.expr(c)?, self.expr(x)?);
                if let Shape::Dict(k, _) = self.st.shape(tc) {
                    self.unify(tx, k, sp)?;
                } else if self.st.prim_of(tc) == Some(Prim::Str) {
                    let s = self.st.prim(Prim::Str);
                    self.unify(tx, s, sp)?;
                } else {
                    let l = self.st.list(tx);
                    self.unify(tc, l, sp)?;
                    self.checks.push((tx, Need::PrimElem, sp));
                }
                Ok(self.st.prim(Prim::Bool))
            }
            B::Chars => {
                let [a] = pos[..] else { return fl(concat!("«", w!(fn.chars), "» بوسائط غير متوقعة"), sp) };
                let t = self.expr(a)?;
                let s = self.st.prim(Prim::Str);
                self.unify(t, s, sp)?;
                let s2 = self.st.prim(Prim::Str);
                Ok(self.st.list(s2))
            }
            B::Starts | B::Ends | B::Replace => {
                let want = if b == B::Replace { 3 } else { 2 };
                if args.len() != want || args[0].name.is_some() || args[1..].iter().any(|a| a.name.is_none()) {
                    return fl("وسائط نصية غير متوقعة", sp);
                }
                for a in args {
                    let t = self.expr(&a.value)?;
                    let s = self.st.prim(Prim::Str);
                    self.unify(t, s, sp)?;
                }
                Ok(self.st.prim(if b == B::Replace { Prim::Str } else { Prim::Bool }))
            }
            B::Filter => {
                let [la, fa] = &args[..] else { return fl("ترشيح بوسائط غير متوقعة", sp) };
                let ExprKind::Lambda { params, body } = &fa.value.kind else { return fl("ترشيح بغير شرط", sp) };
                let lt = self.expr(&la.value)?;
                let el = self.st.fresh();
                let l = self.st.list(el);
                self.unify(lt, l, sp)?;
                self.checks.push((el, Need::PrimElem, sp));
                let mut sc = HashMap::new();
                sc.insert(params[0].name.clone(), el);
                self.scopes.push(sc);
                let bt = self.expr(body)?;
                self.scopes.pop();
                let bb = self.st.prim(Prim::Bool);
                self.unify(bt, bb, sp)?;
                Ok(lt)
            }
            B::Index => {
                let [l, i] = pos[..] else { return fl("فهرس بغير وسيطين", sp) };
                let (tl, ti) = (self.expr(l)?, self.expr(i)?);
                if self.st.prim_of(tl) == Some(Prim::Str) {
                    let ii = self.st.prim(Prim::Int);
                    self.unify(ti, ii, sp)?;
                    self.checks.push((ti, Need::NoNum, sp));
                    return Ok(self.st.prim(Prim::Str));
                }
                match self.st.shape(tl) {
                    Shape::Dict(k, v) => {
                        self.unify(ti, k, sp)?;
                        return Ok(v);
                    }
                    Shape::Var if self.st.prim_of(ti) == Some(Prim::Str) => {
                        let (k, v) = (self.st.fresh(), self.st.fresh());
                        let d = self.st.dict(k, v);
                        self.unify(tl, d, sp)?;
                        self.unify(ti, k, sp)?;
                        self.checks.push((k, Need::DictKey, sp));
                        return Ok(v);
                    }
                    _ => {}
                }
                let ii = self.st.prim(Prim::Int);
                self.unify(ti, ii, sp).map_err(|_| Flex { reason: "فهرس غير صحيح (مفتاح غير عدد)".into(), span: sp })?;
                self.checks.push((ti, Need::NoNum, sp));
                let el = self.st.fresh();
                let ls = self.st.list(el);
                self.unify(tl, ls, sp).map_err(|_| Flex { reason: "فهرسة غير قائمة (نص)".into(), span: sp })?;
                self.checks.push((el, Need::PrimElem, sp));
                Ok(el)
            }
            B::Put => {
                if args.len() != 3 {
                    return fl("كتابة عنصر بوسائط غير متوقعة", sp);
                }
                let (v, l, i) = (&args[0].value, &args[1].value, &args[2].value);
                let (tv, tl, ti) = (self.expr(v)?, self.expr(l)?, self.expr(i)?);
                if !self.is_place(l) {
                    return fl("كتابة عنصر في غير متغير", sp);
                }
                match self.st.shape(tl) {
                    Shape::Dict(k, vv) => {
                        self.unify(ti, k, sp)?;
                        self.unify(tv, vv, sp)?;
                        self.checks.push((tv, Need::PrimElem, sp));
                        return Ok(self.st.prim(Prim::Unit));
                    }
                    Shape::Var if self.st.prim_of(ti) == Some(Prim::Str) => {
                        let k = self.st.fresh();
                        let d = self.st.dict(k, tv);
                        self.unify(tl, d, sp)?;
                        self.unify(ti, k, sp)?;
                        self.checks.push((k, Need::DictKey, sp));
                        self.checks.push((tv, Need::PrimElem, sp));
                        return Ok(self.st.prim(Prim::Unit));
                    }
                    _ => {}
                }
                let ii = self.st.prim(Prim::Int);
                self.unify(ti, ii, sp).map_err(|_| Flex { reason: "فهرس كتابة غير عدد".into(), span: sp })?;
                self.checks.push((ti, Need::NoNum, sp));
                let ls = self.st.list(tv);
                self.unify(tl, ls, sp).map_err(|_| Flex { reason: "كتابة عنصر في غير قائمة".into(), span: sp })?;
                self.checks.push((tv, Need::PrimElem, sp));
                Ok(self.st.prim(Prim::Unit))
            }
            B::Keys | B::Values => {
                let [a] = pos[..] else { return fl(concat!("«", w!(fn.keys), "/", w!(fn.values), "» بوسائط غير متوقعة"), sp) };
                let t = self.expr(a)?;
                let (k, v) = match self.st.shape(t) {
                    Shape::Dict(k, v) => (k, v),
                    _ => return fl(concat!("«", w!(fn.keys), "/", w!(fn.values), "» على غير قاموس معروف"), sp),
                };
                Ok(self.st.list(if b == B::Keys { k } else { v }))
            }
            B::Ord | B::Chr => {
                let [a] = pos[..] else { return fl(concat!("«", w!(fn.ord), "/", w!(fn.chr), "» بوسائط غير متوقعة"), sp) };
                let t = self.expr(a)?;
                let (inp, out) = if b == B::Ord { (Prim::Str, Prim::Int) } else { (Prim::Int, Prim::Str) };
                let i = self.st.prim(inp);
                self.unify(t, i, sp)?;
                Ok(self.st.prim(out))
            }
            B::Succeeded => {
                let [a] = pos[..] else { return fl(concat!("«", w!(fn.succeeded), "» بوسائط غير متوقعة"), sp) };
                let t = self.expr(a)?;
                match self.st.shape(t) {
                    Shape::Res(_) | Shape::Opt(_) => Ok(self.st.prim(Prim::Bool)),
                    _ => fl(concat!("«", w!(fn.succeeded), "» على نوع غير معلوم"), sp),
                }
            }
            B::Fallback => {
                let [x, y] = pos[..] else { return fl(concat!("«", w!(kw.at), " ", w!(ctx.failure), "» بوسائط غير متوقعة"), sp) };
                let (tx, ty) = (self.expr(x)?, self.expr(y)?);
                match self.st.shape(tx) {
                    Shape::Res(v) | Shape::Opt(v) => {
                        self.unify(v, ty, sp)?;
                        Ok(v)
                    }
                    _ => fl(concat!("«", w!(kw.at), " ", w!(ctx.failure), "» على نوع غير معلوم"), sp),
                }
            }
            B::Remove => {
                let (x, c) = match (&args[..], args.len()) {
                    ([a, c], 2) if a.name.is_none() && c.name.is_some() => (&a.value, &c.value),
                    _ => return fl(concat!("«", w!(fn.remove), "» بوسائط غير متوقعة"), sp),
                };
                let (tx, tc) = (self.expr(x)?, self.expr(c)?);
                if !self.is_place(c) {
                    return fl(concat!("«", w!(fn.remove), "» من غير متغير"), sp);
                }
                match self.st.shape(tc) {
                    Shape::Dict(k, _) => self.unify(tx, k, sp)?,
                    _ => {
                        let ii = self.st.prim(Prim::Int);
                        self.unify(tx, ii, sp)?;
                        self.checks.push((tx, Need::NoNum, sp));
                        let el = self.st.fresh();
                        let l = self.st.list(el);
                        self.unify(tc, l, sp)?;
                        self.checks.push((el, Need::PrimElem, sp));
                    }
                }
                Ok(self.st.prim(Prim::Unit))
            }
            B::DictGet => {
                let (key, d) = match (&args[..], args.len()) {
                    ([a, c], 2) if a.name.is_none() && c.name.is_some() => (&a.value, &c.value),
                    _ => return fl(concat!("«", w!(fn.value), "» بوسائط غير متوقعة"), sp),
                };
                let (tk, td) = (self.expr(key)?, self.expr(d)?);
                match self.st.shape(td) {
                    Shape::Dict(k, v) => {
                        self.unify(tk, k, sp)?;
                        Ok(v)
                    }
                    _ => fl(concat!("«", w!(fn.value), "» على غير قاموس معروف"), sp),
                }
            }
        }
    }
}

pub fn const_int(e: &Expr) -> Option<i64> {
    match &e.kind {
        ExprKind::Int(n) => Some(*n),
        ExprKind::Unary { op: UnaryOp::Neg, expr } => match expr.kind {
            ExprKind::Int(n) => Some(-n),
            _ => None,
        },
        _ => None,
    }
}

pub fn is_const_expr(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) => true,
        ExprKind::Str(ps) => ps.iter().all(|p| matches!(p, StrPart::Text(_))),
        ExprKind::Unary { op: UnaryOp::Neg, expr } => matches!(expr.kind, ExprKind::Int(_) | ExprKind::Float(_)),
        _ => false,
    }
}

/// أسماء كل ما عُرِّف بـ«ثابت» في أي موضع (تحفظي: على مستوى الاسم)
fn collect_consts(b: &[Stmt], out: &mut HashSet<String>) {
    for s in b {
        match &s.kind {
            StmtKind::Bind { mutable: false, name, .. } => {
                out.insert(name.name.clone());
            }
            StmtKind::Fn(d) => collect_consts(&d.body, out),
            StmtKind::If { branches, else_block } => {
                for (_, b) in branches {
                    collect_consts(b, out);
                }
                if let Some(e) = else_block {
                    collect_consts(e, out);
                }
            }
            StmtKind::While { body, .. } | StmtKind::For { body, .. } => collect_consts(body, out),
            StmtKind::Match { arms, .. } => {
                for a in arms {
                    collect_consts(&a.body, out);
                }
            }
            StmtKind::Type(t) => {
                for m in &t.methods {
                    collect_consts(&m.def.body, out);
                }
            }
            _ => {}
        }
    }
}

pub fn has_num(t: &RTy) -> bool {
    match t {
        RTy::Num => true,
        RTy::List(e) | RTy::Res(e) | RTy::Opt(e) => has_num(e),
        RTy::Dict(k, v) => has_num(k) || has_num(v),
        _ => false,
    }
}

pub fn always_returns(b: &[Stmt]) -> bool {
    b.iter().any(|s| match &s.kind {
        StmtKind::Return(_) => true,
        StmtKind::Match { arms, .. } => !arms.is_empty() && arms.iter().all(|a| always_returns(&a.body)),
        StmtKind::If { branches, else_block } => else_block.as_ref().is_some_and(|e| always_returns(e)) && branches.iter().all(|(_, b)| always_returns(b)),
        _ => false,
    })
}

/// هل تُعدَّل القائمة `name` داخل الكتلة؟ (متحفظ: تمريرها لأي دالة غير للقراءة يعدّ تعديلًا)
pub fn mutates_name(b: &[Stmt], name: &str) -> bool {
    b.iter().any(|s| stmt_mut(s, name))
}

fn stmt_mut(s: &Stmt, n: &str) -> bool {
    match &s.kind {
        StmtKind::Bind { value, .. } => expr_mut(value, n),
        StmtKind::Assign { target, value, .. } => matches!(&target.kind, ExprKind::Name(i) if i.name == n) || expr_mut(value, n),
        StmtKind::Expr(e) => expr_mut(e, n),
        StmtKind::If { branches, else_block } => branches.iter().any(|(c, b)| expr_mut(c, n) || mutates_name(b, n)) || else_block.as_ref().is_some_and(|b| mutates_name(b, n)),
        StmtKind::While { cond, body, .. } => expr_mut(cond, n) || mutates_name(body, n),
        StmtKind::For { iter, body, .. } => expr_mut(iter, n) || mutates_name(body, n),
        StmtKind::Return(Some(e)) => expr_mut(e, n),
        StmtKind::Match { scrutinee, arms } => expr_mut(scrutinee, n) || arms.iter().any(|a| mutates_name(&a.body, n)),
        _ => false,
    }
}

fn is_name(e: &Expr, n: &str) -> bool {
    matches!(&e.kind, ExprKind::Name(i) if i.name == n)
}

fn expr_mut(e: &Expr, n: &str) -> bool {
    match &e.kind {
        ExprKind::Call { callee, args } => {
            let readonly = matches!(&callee.kind, ExprKind::Name(f) if {
                let c = normalize_ident(crate::words::canon(&f.name));
                [SAY_FN, INDEX_FN, w!(fn.len), w!(fn.sum), w!(fn.abs), w!(fn.sqrt), w!(fn.float), w!(fn.text), w!(fn.max), w!(fn.min)].iter().any(|w| normalize_ident(w) == f.name || normalize_ident(w) == c)
            });
            args.iter().any(|a| (!readonly && is_name(&a.value, n)) || expr_mut(&a.value, n))
        }
        ExprKind::Unary { expr, .. } => expr_mut(expr, n),
        ExprKind::Binary { left, right, .. } => expr_mut(left, n) || expr_mut(right, n),
        ExprKind::Cond { cond, then, other } => expr_mut(cond, n) || expr_mut(then, n) || expr_mut(other, n),
        ExprKind::List(v) => v.iter().any(|x| expr_mut(x, n)),
        ExprKind::Str(ps) => ps.iter().any(|p| matches!(p, StrPart::Expr(x) if expr_mut(x, n))),
        _ => false,
    }
}
