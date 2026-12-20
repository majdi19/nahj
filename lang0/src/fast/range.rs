//! تحليل مجالات الأعداد الصحيحة: يثبت أي جمع/طرح/ضرب لا يتجاوز i64، فيُولَّد حسابًا عاديًا بلا فحص.
//! الأساس: كل «عدد» (طول قائمة/نص/قاموس) أقل من 2^30 (وإلا ينتقل `lenc` إلى المسار البطيء)، وحدود حلقات `لكل`،
//! والثوابت، وتمرير المجالات بين الدوال (اتحاد مجالات الوسائط في كل نداء، مع توسيع إلى المطلق بعد بضع جولات).
use super::infer::*;
use crate::ast::*;
use std::collections::{HashMap, HashSet};

type Iv = (i128, i128);
const TOP: Iv = (i64::MIN as i128, i64::MAX as i128);
pub const LEN_MAX: i128 = (1 << 30) - 1;

fn fits(r: Iv) -> bool {
    r.0 >= TOP.0 && r.1 <= TOP.1
}
fn join(a: Option<Iv>, b: Iv) -> Option<Iv> {
    Some(match a {
        None => b,
        Some(a) => (a.0.min(b.0), a.1.max(b.1)),
    })
}

fn walk_expr(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    f(e);
    match &e.kind {
        ExprKind::Str(ps) => {
            for p in ps {
                if let StrPart::Expr(x) = p {
                    walk_expr(x, f);
                }
            }
        }
        ExprKind::List(v) => v.iter().for_each(|x| walk_expr(x, f)),
        ExprKind::Dict(v) => v.iter().for_each(|(a, b)| {
            walk_expr(a, f);
            walk_expr(b, f)
        }),
        ExprKind::Unary { expr, .. } => walk_expr(expr, f),
        ExprKind::Binary { left, right, .. } => {
            walk_expr(left, f);
            walk_expr(right, f)
        }
        ExprKind::Call { callee, args } => {
            walk_expr(callee, f);
            args.iter().for_each(|a| walk_expr(&a.value, f))
        }
        ExprKind::Field { object, .. } => walk_expr(object, f),
        ExprKind::Index { object, index } => {
            walk_expr(object, f);
            walk_expr(index, f)
        }
        ExprKind::Try(x) => walk_expr(x, f),
        ExprKind::Lambda { body, .. } => walk_expr(body, f),
        ExprKind::Cond { cond, then, other } => {
            walk_expr(cond, f);
            walk_expr(then, f);
            walk_expr(other, f)
        }
        _ => {}
    }
}

fn pat_names(p: &Pattern, out: &mut Vec<String>) {
    match p {
        Pattern::Name(i) => out.push(i.name.clone()),
        Pattern::Ctor { args, .. } => args.iter().for_each(|a| pat_names(a, out)),
        Pattern::List(v, _) => v.iter().for_each(|a| pat_names(a, out)),
        _ => {}
    }
}

fn walk_stmts(b: &[Stmt], fe: &mut dyn FnMut(&Expr), fs: &mut dyn FnMut(&Stmt)) {
    for s in b {
        fs(s);
        match &s.kind {
            StmtKind::Bind { value, .. } => walk_expr(value, fe),
            StmtKind::Assign { target, value, .. } => {
                walk_expr(target, fe);
                walk_expr(value, fe)
            }
            StmtKind::Expr(e) => walk_expr(e, fe),
            StmtKind::If { branches, else_block } => {
                for (c, bl) in branches {
                    walk_expr(c, fe);
                    walk_stmts(bl, fe, fs);
                }
                if let Some(bl) = else_block {
                    walk_stmts(bl, fe, fs);
                }
            }
            StmtKind::While { cond, body, .. } => {
                walk_expr(cond, fe);
                walk_stmts(body, fe, fs)
            }
            StmtKind::For { iter, body, .. } => {
                walk_expr(iter, fe);
                walk_stmts(body, fe, fs)
            }
            StmtKind::Return(Some(e)) => walk_expr(e, fe),
            StmtKind::Match { scrutinee, arms } => {
                walk_expr(scrutinee, fe);
                for a in arms {
                    walk_stmts(&a.body, fe, fs);
                }
            }
            _ => {}
        }
    }
}

struct An<'a, 'c> {
    cx: &'c Cx<'a>,
    pivs: Vec<Vec<Option<Iv>>>,
    newp: Vec<Vec<Option<Iv>>>,
    exposed: HashSet<usize>,
    safe: HashSet<usize>,
    env: HashMap<String, Iv>,
    stable: HashSet<String>,
    final_pass: bool,
}

impl<'a, 'c> An<'a, 'c> {
    fn is_int(&self, e: &Expr) -> bool {
        self.cx.etypes.get(&key(e)).and_then(|&t| self.cx.st.resolve(t)) == Some(RTy::Int)
    }

    /// أسماء مستقرة: رُبطت مرة واحدة ولم تُسنَد ولم تُمرَّر في موضع «عدّل»
    fn compute_stable(&mut self, params: &[Param], body: &[&Stmt]) {
        let mut binders: HashMap<String, usize> = HashMap::new();
        let mut assigned: HashSet<String> = HashSet::new();
        for p in params {
            *binders.entry(p.name.name.clone()).or_default() += 1;
        }
        let cx = self.cx;
        let mut names_in_lambdas: Vec<String> = vec![];
        let mut mutated_args: Vec<String> = vec![];
        let mut fe = |e: &Expr| match &e.kind {
            ExprKind::Lambda { params, .. } => names_in_lambdas.extend(params.iter().map(|p| p.name.clone())),
            ExprKind::Call { callee, args } => {
                if let ExprKind::Name(f) = &callee.kind {
                    let mut targets: Vec<usize> = vec![];
                    if let Some(&fi) = cx.fn_idx.get(&f.name) {
                        targets.push(fi);
                    }
                    if let Some(v) = cx.method_idx.get(&f.name) {
                        targets.extend(v.iter().map(|x| x.1));
                    }
                    if targets.iter().any(|&fi| cx.fns[fi].def.is_some_and(|d| d.mutating)) {
                        if let Some(a) = args.first() {
                            if let ExprKind::Name(n) = &a.value.kind {
                                mutated_args.push(n.name.clone());
                            }
                        }
                    }
                }
            }
            _ => {}
        };
        let mut binds: Vec<String> = vec![];
        let mut asg: Vec<String> = vec![];
        let mut fs = |s: &Stmt| match &s.kind {
            StmtKind::Bind { name, .. } => binds.push(name.name.clone()),
            StmtKind::For { var, .. } => binds.push(var.name.clone()),
            StmtKind::Assign { target, .. } => {
                if let ExprKind::Name(n) = &target.kind {
                    asg.push(n.name.clone());
                }
            }
            StmtKind::Match { arms, .. } => {
                for a in arms {
                    pat_names(&a.pattern, &mut binds);
                }
            }
            _ => {}
        };
        for st in body {
            walk_stmts(std::slice::from_ref(*st), &mut fe, &mut fs);
        }
        for n in binds.into_iter().chain(names_in_lambdas) {
            *binders.entry(n).or_default() += 1;
        }
        assigned.extend(asg);
        assigned.extend(mutated_args);
        self.stable = binders.into_iter().filter(|(n, c)| *c == 1 && !assigned.contains(n)).map(|(n, _)| n).collect();
    }

    fn stmts(&mut self, b: &[Stmt]) {
        for s in b {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Bind { name, value, .. } => {
                let iv = self.expr(value);
                if self.is_int(value) && self.stable.contains(&name.name) {
                    self.env.insert(name.name.clone(), iv);
                }
            }
            StmtKind::Assign { target, value, .. } => {
                self.expr(target);
                self.expr(value);
            }
            StmtKind::Expr(e) => {
                self.expr(e);
            }
            StmtKind::If { branches, else_block } => {
                for (c, bl) in branches {
                    self.expr(c);
                    self.stmts(bl);
                }
                if let Some(bl) = else_block {
                    self.stmts(bl);
                }
            }
            StmtKind::While { cond, body, .. } => {
                self.expr(cond);
                self.stmts(body);
            }
            StmtKind::For { var, iter, body, .. } => {
                let mut handled = false;
                if let ExprKind::Call { callee, args } = &iter.kind {
                    if let ExprKind::Name(n) = &callee.kind {
                        let asc = n.name == crate::parser::RANGE_FN;
                        let desc = n.name == crate::parser::RANGE_DOWN_FN;
                        if (asc || desc) && args.len() == 2 {
                            let a = self.expr(&args[0].value);
                            let b = self.expr(&args[1].value);
                            let r = if asc { (a.0, b.1.max(a.0)) } else { (b.0.min(a.1), a.1) };
                            if self.stable.contains(&var.name) && fits(r) {
                                self.env.insert(var.name.clone(), r);
                            }
                            handled = true;
                        }
                    }
                }
                if !handled {
                    self.expr(iter);
                }
                self.stmts(body);
            }
            StmtKind::Return(Some(e)) => {
                self.expr(e);
            }
            StmtKind::Match { scrutinee, arms } => {
                self.expr(scrutinee);
                for a in arms {
                    self.stmts(&a.body);
                }
            }
            _ => {}
        }
    }

    fn expr(&mut self, e: &Expr) -> Iv {
        match &e.kind {
            ExprKind::Int(n) => (*n as i128, *n as i128),
            ExprKind::Name(id) => {
                if self.is_int(e) {
                    self.env.get(&id.name).copied().unwrap_or(TOP)
                } else {
                    TOP
                }
            }
            ExprKind::Unary { op, expr } => {
                let a = self.expr(expr);
                if *op == UnaryOp::Neg && self.is_int(e) && a.0 > TOP.0 {
                    (-a.1, -a.0)
                } else {
                    TOP
                }
            }
            ExprKind::Binary { op, left, right } => {
                let a = self.expr(left);
                let b = self.expr(right);
                if !self.is_int(e) || !self.is_int(left) || !self.is_int(right) {
                    return TOP;
                }
                use BinOp::*;
                let r = match op {
                    Add => (a.0 + b.0, a.1 + b.1),
                    Sub => (a.0 - b.1, a.1 - b.0),
                    Mul => {
                        let c = [a.0 * b.0, a.0 * b.1, a.1 * b.0, a.1 * b.1];
                        (*c.iter().min().unwrap(), *c.iter().max().unwrap())
                    }
                    IntDiv => {
                        return match right.kind {
                            ExprKind::Int(k) if k > 0 => (a.0.div_euclid(k as i128), a.1.div_euclid(k as i128)),
                            _ => TOP,
                        }
                    }
                    Mod => {
                        return match right.kind {
                            ExprKind::Int(k) if k > 0 => (0, k as i128 - 1),
                            _ => TOP,
                        }
                    }
                    _ => return TOP,
                };
                if fits(r) {
                    if self.final_pass {
                        self.safe.insert(key(e));
                    }
                    r
                } else {
                    TOP
                }
            }
            ExprKind::Call { callee, args } => {
                let ivs: Vec<Iv> = args.iter().map(|a| self.expr(&a.value)).collect();
                let ExprKind::Name(f) = &callee.kind else { return TOP };
                let mut target: Option<usize> = self.cx.fn_idx.get(&f.name).copied();
                if target.is_none() && self.cx.method_idx.contains_key(&f.name) && !args.is_empty() && args[0].name.is_none() {
                    // نداء طريقة: معاملات الطرق تبقى مطلقة
                    return TOP;
                }
                if let Some(fi) = target.take() {
                    if let Some(d) = self.cx.fns[fi].def {
                        if let Some(map) = self.cx.map_args(d, args) {
                            let mut seen = vec![false; d.params.len()];
                            for (iv, &k) in ivs.iter().zip(&map) {
                                seen[k] = true;
                                self.newp[fi][k] = join(self.newp[fi][k], *iv);
                            }
                            for k in 0..d.params.len() {
                                if !seen[k] {
                                    let iv = match d.params[k].default.as_ref().map(|x| &x.kind) {
                                        Some(ExprKind::Int(n)) => (*n as i128, *n as i128),
                                        _ => TOP,
                                    };
                                    self.newp[fi][k] = join(self.newp[fi][k], iv);
                                }
                            }
                        } else {
                            self.exposed.insert(fi);
                        }
                    }
                    return TOP;
                }
                // طول: كل مسارات `عدد/طول` تمرّ بـlenc الذي ينتقل إلى المسار البطيء عند 2^30
                let canon = crate::lexer::normalize_ident(crate::words::canon(&f.name));
                if matches!(self.cx.builtins.get(&f.name).or_else(|| self.cx.builtins.get(&canon)), Some(B::Len)) && args.len() == 1 {
                    return (0, LEN_MAX);
                }
                TOP
            }
            ExprKind::List(v) => {
                v.iter().for_each(|x| {
                    self.expr(x);
                });
                TOP
            }
            ExprKind::Cond { cond, then, other } => {
                self.expr(cond);
                self.expr(then);
                self.expr(other);
                TOP
            }
            ExprKind::Try(x) => {
                self.expr(x);
                TOP
            }
            ExprKind::Str(ps) => {
                for p in ps {
                    if let StrPart::Expr(x) = p {
                        self.expr(x);
                    }
                }
                TOP
            }
            _ => TOP,
        }
    }

    fn run_fn(&mut self, fi: usize, prog: &Program) {
        self.env.clear();
        let f = &self.cx.fns[fi];
        let (params, body): (&[Param], Vec<&Stmt>) = match f.def {
            Some(d) => (&d.params[..], d.body.iter().collect()),
            None => (&[], prog.stmts.iter().filter(|s| !matches!(s.kind, StmtKind::Fn(_))).collect()),
        };
        self.compute_stable(params, &body);
        for (k, p) in params.iter().enumerate() {
            let t = self.cx.st.resolve(f.params[k]);
            if t == Some(RTy::Int) && self.stable.contains(&p.name.name) && !self.exposed.contains(&fi) {
                let iv = self.pivs[fi][k].unwrap_or(TOP);
                self.env.insert(p.name.name.clone(), iv);
            }
        }
        for s in body {
            self.stmt(s);
        }
    }
}

/// مفاتيح التعابير (`key`) الثنائية صحيح×صحيح التي لا يتجاوز ناتجها i64
pub fn analyze(cx: &Cx, prog: &Program) -> HashSet<usize> {
    let nf = cx.fns.len();
    let np: Vec<usize> = cx.fns.iter().map(|f| f.def.map(|d| d.params.len()).unwrap_or(0)).collect();
    let mut exposed: HashSet<usize> = HashSet::new();
    for v in cx.method_idx.values() {
        exposed.extend(v.iter().map(|x| x.1));
    }
    let mut an = An {
        cx,
        pivs: np.iter().map(|&n| vec![None; n]).collect(),
        newp: np.iter().map(|&n| vec![None; n]).collect(),
        exposed,
        safe: HashSet::new(),
        env: HashMap::new(),
        stable: HashSet::new(),
        final_pass: false,
    };
    // بتر الدوال المرنة: لا تُولَّد
    let live: Vec<bool> = cx.fns.iter().map(|f| f.flex.is_none()).collect();
    for iter in 0..8 {
        an.newp = np.iter().map(|&n| vec![None; n]).collect();
        for fi in 0..nf {
            if live[fi] && (an.exposed.contains(&fi) || an.pivs[fi].iter().all(|p| p.is_some())) {
                an.run_fn(fi, prog);
            }
        }
        let mut changed = false;
        for fi in 0..nf {
            for k in 0..np[fi] {
                let mut nv = an.newp[fi][k];
                if nv != an.pivs[fi][k] {
                    changed = true;
                    if iter >= 4 {
                        nv = Some(TOP);
                    }
                    an.pivs[fi][k] = nv;
                }
            }
        }
        if !changed {
            break;
        }
        if iter == 7 {
            for fi in 0..nf {
                for k in 0..np[fi] {
                    an.pivs[fi][k] = Some(TOP);
                }
            }
        }
    }
    an.final_pass = true;
    an.safe.clear();
    an.newp = np.iter().map(|&n| vec![None; n]).collect();
    for fi in 0..nf {
        if live[fi] {
            an.run_fn(fi, prog);
        }
    }
    an.safe
}

/// هل يُذكر الاسم في الكتلة؟
pub fn mentions_block(b: &[Stmt], n: &str) -> bool {
    let mut found = false;
    walk_stmts(b, &mut |e: &Expr| {
        if matches!(&e.kind, ExprKind::Name(i) if i.name == n) {
            found = true;
        }
    }, &mut |_s: &Stmt| {});
    found
}

pub fn mentions_expr(e: &Expr, n: &str) -> bool {
    let mut found = false;
    walk_expr(e, &mut |x: &Expr| {
        if matches!(&x.kind, ExprKind::Name(i) if i.name == n) {
            found = true;
        }
    });
    found
}
