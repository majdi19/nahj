//! Statements, declarations (functions, types, enums), `حسب` and the final assembly.

use super::expr::*;
use super::infer::{kw_start, map_args, Member};
use super::*;

fn is_decl(s: &Stmt) -> bool {
    matches!(s.kind, StmtKind::Fn(_) | StmtKind::Type(_) | StmtKind::Enum(_))
}

fn returns_value(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|s| match &s.kind {
        StmtKind::Return(Some(_)) => true,
        StmtKind::If { branches, else_block } => {
            branches.iter().any(|(_, b)| returns_value(b)) || else_block.as_ref().map_or(false, |b| returns_value(b))
        }
        StmtKind::While { body, .. } | StmtKind::For { body, .. } => returns_value(body),
        StmtKind::Match { arms, .. } => arms.iter().any(|a| returns_value(&a.body)),
        _ => false,
    })
}

/// Roots mutated in place inside a block (used for loop snapshots / loop variable copies).
fn mutated_in(g: &Gen, stmts: &[Stmt]) -> HashSet<String> {
    let mut m = HashSet::new();
    g.mut_roots_block_pub(stmts, &mut m);
    m
}

fn lit_default(e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::Int(n) => Some(n.to_string()),
        ExprKind::BigInt(n) => Some(n.to_string()),
        ExprKind::Float(f) => Some(format!("{:?}", f)),
        ExprKind::Bool(b) => Some((if *b { "True" } else { "False" }).to_string()),
        ExprKind::Str(p) if p.is_empty() => Some("\"\"".to_string()),
        ExprKind::Str(p) if p.len() == 1 => match &p[0] {
            StrPart::Text(t) => Some(py_str(t, '"')),
            _ => None,
        },
        _ => None,
    }
}

fn ann_of(t: &Ty) -> &'static str {
    match t {
        Ty::Int => "int",
        Ty::Float | Ty::Num => "float",
        Ty::Str => "str",
        Ty::Bool => "bool",
        Ty::List(_) => "list",
        Ty::Dict => "dict",
        _ => "Any",
    }
}

impl Gen {
    pub(super) fn mut_roots_block_pub(&self, stmts: &[Stmt], out: &mut HashSet<String>) {
        self.mut_roots_block(stmts, out)
    }

    pub(super) fn generate(&mut self, prog: &Program) {
        self.frames.push(Frame::new(false));
        self.scope_name = String::new();
        self.mutated = self.main_mutated.clone();
        self.out.clear();
        self.ind = 0;
        let main: Vec<&Stmt> = prog.stmts.iter().filter(|s| !is_decl(s)).collect();
        for s in &main {
            self.gen_stmt(s);
        }
        self.main_lines = std::mem::take(&mut self.out);
        // names of module-level variables are taken for every function that is generated next
        let used: Vec<String> = self.frames[0].used.iter().cloned().collect();
        self.module_used.extend(used);
        // declarations, in source order
        for s in prog.stmts.iter().filter(|s| is_decl(s)) {
            self.gen_stmt(s);
            self.out.push(String::new());
            self.out.push(String::new());
        }
        self.decls = std::mem::take(&mut self.out);
    }

    fn gen_block(&mut self, stmts: &[Stmt]) {
        // a nested function takes its values where it is written (`gen_fn`), so it stays there. When something uses a function
        // of this block before that, the functions also come first, with the values of the start of the block (as in the
        // interpreter: hoisted, then captured again at the definition)
        let hoist = stmts.iter().rposition(is_decl).map_or(false, |last| {
            let mut used = vec![];
            stmts[..last].iter().enumerate().any(|(i, s)| {
                if !is_decl(s) {
                    names_in_block(std::slice::from_ref(s), &mut used);
                    // and what the functions it uses use
                    let mut left: Vec<&FnDef> = stmts.iter().filter_map(|s| if let StmtKind::Fn(d) = &s.kind { Some(d) } else { None }).collect();
                    while let Some(k) = left.iter().position(|d| used.iter().any(|u| canon(u) == canon(&d.name.name))) {
                        names_in_block(&left.remove(k).body, &mut used);
                    }
                }
                matches!(&stmts[i + 1].kind, StmtKind::Fn(d) if used.iter().any(|u| canon(u) == canon(&d.name.name)))
            })
        });
        let is_fn = |s: &Stmt| matches!(s.kind, StmtKind::Fn(_));
        for s in stmts.iter().filter(|s| is_decl(s) && (hoist || !is_fn(s))) {
            self.gen_stmt(s);
            if let StmtKind::Fn(d) = &s.kind {
                // what it uses that does not exist yet must not become a variable of this function that is made later
                let mut names = vec![];
                names_in_block(&d.body, &mut names);
                for n in names {
                    if !d.params.iter().any(|p| p.name.name == n) && matches!(self.resolve(&n).0, Res::None) {
                        self.cur().used.insert(translit(&n));
                    }
                }
            }
        }
        let rest: Vec<&Stmt> = stmts.iter().filter(|s| !is_decl(s) || is_fn(s)).collect();
        // أسماء ما بعد كل جملة: عدّاد لكل اسم على الذيل كله، ننقص منه أسماء كل جملة عند بلوغها (بلا نسخ الذيل)
        let track = !self.mutated.is_empty();
        let mut counts: HashMap<String, usize> = HashMap::new();
        let mut per: Vec<Vec<String>> = Vec::new();
        if track {
            for s in &rest {
                let mut names = vec![];
                names_in_block(std::slice::from_ref(*s), &mut names);
                let mut names: Vec<String> = names.iter().map(|n| canon(n)).collect();
                names.sort();
                names.dedup();
                for n in &names {
                    *counts.entry(n.clone()).or_insert(0) += 1;
                }
                per.push(names);
            }
        }
        let mut later_set: HashSet<String> = counts.keys().cloned().collect();
        for (i, s) in rest.iter().enumerate() {
            if track {
                for n in &per[i] {
                    if let Some(c) = counts.get_mut(n) {
                        *c -= 1;
                        if *c == 0 {
                            later_set.remove(n);
                        }
                    }
                }
            }
            if let (true, StmtKind::Fn(d)) = (hoist, &s.kind) {
                let param_py = self.fns[&d.name.name].param_py.clone();
                if self.fn_captures(d, &param_py).is_empty() {
                    continue;
                }
            }
            let saved = self.later.take();
            if track {
                self.later = Some(std::mem::take(&mut later_set));
            }
            self.gen_stmt(s);
            if track {
                later_set = self.later.take().unwrap_or_default();
            }
            self.later = saved;
        }
    }

    /// An indented block with its own scope; `pass` when empty.
    fn body(&mut self, stmts: &[Stmt]) {
        self.ind += 1;
        self.push_scope();
        let mark = self.out.len();
        self.gen_block(stmts);
        if self.out.len() == mark {
            self.emit("pass");
        }
        self.pop_scope();
        self.ind -= 1;
    }

    fn cond(&mut self, c: &Expr) -> String {
        let ty = self.ty(c);
        let s = self.exp(c, P_TERN);
        match ty {
            Ty::Bool => s,
            Ty::Unknown if !self.opts.strict => s,
            _ => {
                self.need("cond");
                format!("_nahj_cond({s})")
            }
        }
    }

    /// Nahj evaluates the right-hand side before it notices that the assignment is not allowed.
    fn eval_for_effects(&mut self, value: &Expr) {
        if matches!(value.kind, ExprKind::Int(_) | ExprKind::BigInt(_) | ExprKind::Float(_) | ExprKind::Bool(_)) {
            return;
        }
        // a bare name is free of effects only when it is a variable; a function without parameters is called by its name
        if let ExprKind::Name(id) = &value.kind {
            if matches!(self.resolve(&id.name).0, Res::Var(_)) {
                return;
            }
        }
        let (s, _) = self.ex(value);
        self.emit(s);
    }

    fn raise(&mut self, msg: &str) {
        self.emit(format!("raise RuntimeError({})", py_str(msg, '"')));
    }

    pub(super) fn place_str(&mut self, e: &Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Name(id) => Some(match self.resolve(&id.name).0 {
                Res::Var(v) => v.py,
                _ => translit(&id.name),
            }),
            ExprKind::Call { callee, args } if matches!(&callee.kind, ExprKind::Name(_)) && args.len() == 1 && args[0].name.is_none() => {
                let ExprKind::Name(f) = &callee.kind else { return None };
                let base = self.place_str(&args[0].value)?;
                let key = self.field_key(&f.name);
                let a = self.names.attr(&key);
                Some(format!("{base}.{a}"))
            }
            _ => None,
        }
    }

    fn gen_stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Bind { mutable, name, value, .. } => {
                if let ExprKind::Lambda { params, body } = &value.kind {
                    self.gen_lambda_def(name, params, body, *mutable);
                    return;
                }
                let v = self.stored(value, Some(&name.name));
                let (py, new) = self.declare(&name.name, *mutable);
                let c = if new { self.emit_comment_suffix(&name.name) } else { String::new() };
                self.emit(format!("{py} = {v}{c}"));
            }
            StmtKind::Assign { target, value, .. } => self.gen_assign(target, value, s.span),
            StmtKind::Expr(e) => self.gen_expr_stmt(e),
            StmtKind::If { branches, else_block } => self.gen_if(branches, else_block),
            StmtKind::While { cond, body, .. } => {
                let mark = self.out.len();
                let c = self.cond(cond);
                let pre = self.out.split_off(mark);
                if pre.is_empty() {
                    self.emit(format!("while {c}:"));
                    self.body(body);
                } else {
                    self.emit("while True:");
                    for p in pre {
                        self.out.push(format!("    {p}"));
                    }
                    self.ind += 1;
                    self.emit(format!("if not ({c}):"));
                    self.emit("    break");
                    self.push_scope();
                    self.gen_block(body);
                    self.pop_scope();
                    self.ind -= 1;
                }
            }
            StmtKind::For { var, iter, body, .. } => self.gen_for(var, iter, body),
            StmtKind::Break => self.emit("break"),
            StmtKind::Continue => self.emit("continue"),
            StmtKind::Return(e) => {
                let v = e.as_ref().map(|e| self.returned(e));
                match (self.inout.clone(), v) {
                    (Some((p, true)), Some(v)) => self.emit(format!("return {v}, {p}")),
                    (Some((p, true)), None) => self.emit(format!("return None, {p}")),
                    (Some((p, false)), _) => self.emit(format!("return {p}")),
                    (None, Some(v)) => self.emit(format!("return {v}")),
                    (None, None) => self.emit("return"),
                }
            }
            StmtKind::Fn(d) => self.gen_fn(d, None),
            StmtKind::Type(t) => self.gen_type(t),
            StmtKind::Enum(e) => self.gen_enum(e),
            StmtKind::Match { scrutinee, arms } => self.gen_match(scrutinee, arms, s.span),
            StmtKind::Use { path } => {
                let n = path.first().map(|p| fold(&p.name)).unwrap_or_default();
                match n.as_str() {
                    wpf!(mod.files) | wpf!(mod.bits) => {}
                    wpf!(mod.math) => self.import("math"),
                    _ => self.err(
                        "T006",
                        s.span,
                        format!("المكتبة «{}» لا تُحوّل إلى بايثون في هذه النسخة.", path.first().map_or("", |p| p.name.as_str())),
                        concat!("المدعوم: ", w!(mod.files), "، ", w!(mod.math), "، ", w!(mod.bits), "."),
                    ),
                }
            }
            StmtKind::Test { .. } | StmtKind::Law(_) | StmtKind::Example(_) => {}
        }
    }

    fn gen_assign(&mut self, target: &Expr, value: &Expr, span: Span) {
        match &target.kind {
            ExprKind::Name(id) => {
                let (r, _) = self.resolve(&id.name);
                match r {
                    Res::Var(v) => {
                        if !v.mutable {
                            self.eval_for_effects(value);
                            self.raise(&format!("لا يمكنك تغيير «{}» لأنه معرّف بـ«{kw_const}».", id.name, kw_const = w!(kw.const)));
                        } else if self.frames.len() > 1 && v.depth == 0 {
                            self.eval_for_effects(value);
                            self.raise(&format!("لا يمكنك تغيير «{}» داخل دالة لأنه معرّف خارجها.", id.name));
                        } else if let Some(line) = self.aug_assign(&v.py, value) {
                            self.emit(line);
                        } else {
                            let val = self.stored(value, Some(&id.name));
                            self.emit(format!("{} = {val}", v.py));
                        }
                    }
                    Res::None => {
                        self.eval_for_effects(value);
                        self.raise(&format!("الاسم «{}» غير معرّف.", id.name))
                    }
                    _ => {
                        self.eval_for_effects(value);
                        self.raise(&format!("لا يمكنك تغيير «{}».", id.name))
                    }
                }
            }
            _ => match self.place_str(target) {
                Some(p) => {
                    let val = self.stored(value, None);
                    self.emit(format!("{p} = {val}"));
                }
                None => self.err("T007", span, "لا يمكن تحويل هذا الإسناد إلى بايثون.", "اجعل الإسناد على اسم متغير أو على حقل منه."),
            },
        }
    }

    /// `س = س + 1` -> `x += 1` (only for numbers and text, where `+=` cannot alias anything).
    fn aug_assign(&mut self, py: &str, value: &Expr) -> Option<String> {
        let ExprKind::Binary { op, left, right } = &value.kind else { return None };
        let w = match op {
            BinOp::Add => "+=",
            BinOp::Sub => "-=",
            BinOp::Mul => "*=",
            _ => return None,
        };
        let ExprKind::Name(l) = &left.kind else { return None };
        match self.resolve(&l.name).0 {
            Res::Var(v) if v.py == py => {}
            _ => return None,
        }
        let (lt, rt) = (self.ty(left), self.ty(right));
        let num = |t: &Ty| matches!(t, Ty::Int | Ty::Float | Ty::Num | Ty::Prim);
        let ok = (num(&lt) && num(&rt)) || (*op == BinOp::Add && lt == Ty::Str && rt == Ty::Str);
        if !ok {
            return None;
        }
        if *op == BinOp::Add && self.doubles(left, right) {
            return None; // `x = x + x` goes through the size check
        }
        if self.int_product(left, right) {
            if *op == BinOp::Mul && !self.opts.contest {
                return None; // an integer product goes through `_nahj_mul` (the size limit)
            }
            self.need("plus");
        }
        let r = self.exp(right, P_TERN);
        Some(format!("{py} {w} {r}"))
    }

    fn gen_expr_stmt(&mut self, e: &Expr) {
        if let ExprKind::Call { callee, args } = &e.kind {
            if let ExprKind::Name(h) = &callee.kind {
                let first = args.iter().find(|a| a.name.is_none()).map(|a| &a.value);
                let member = first.map_or(false, |f| !matches!(self.member_applies(&h.name, f), Ok(None)));
                if !member {
                    match self.resolve(&h.name).0 {
                        Res::Builtin(b) => {
                            if matches!(b, "append" | "remove" | "sort" | "reverse" | "put") {
                                self.gen_mutating(b, h, args, e.span);
                                return;
                            }
                            if b == "say" {
                                let items: Vec<String> = args.iter().map(|a| self.show_item(&a.value)).collect();
                                self.emit(format!("print({})", items.join(", ")));
                                return;
                            }
                        }
                        Res::Fn(k) => {
                            let def = self.fns[&k].def.clone();
                            if def.mutating && def.params.first().map_or(false, |p| p.prep.is_none()) {
                                self.gen_inout_call(&k, args, e.span);
                                return;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        let (s, _) = self.ex(e);
        self.emit(s);
    }

    fn gen_inout_call(&mut self, k: &str, args: &[Arg], span: Span) {
        let f = self.fns[k].clone();
        let slots = map_args(&f.def, args);
        let Some(ai) = slots.first().copied().flatten() else {
            self.err("T003", span, format!("تتطلب «{}» متغيرًا لتعديله.", f.def.name.name), "");
            return;
        };
        let Some(place) = self.place_str(&args[ai].value) else {
            self.err("T003", span, format!("تتطلب «{}» اسم متغير لتعديله.", f.def.name.name), "");
            return;
        };
        let mut rest: Vec<Arg> = vec![];
        let mut first_val = place.clone();
        for (i, a) in args.iter().enumerate() {
            if i == ai {
                first_val = self.exp(&a.value, P_TERN);
            } else {
                rest.push(a.clone());
            }
        }
        // build the call text: first param positional, then the rest
        let mut parts = vec![first_val];
        let mut gap = false;
        for (pi, slot) in slots.iter().enumerate().skip(1) {
            match slot {
                Some(i) => {
                    let v = self.exp(&args[*i].value, P_TERN);
                    parts.push(if gap || kw_start(&f.def.params).map_or(false, |k| pi >= k) { format!("{}={v}", f.param_py[pi]) } else { v });
                }
                None => gap = true,
            }
        }
        let call = format!("{}({})", f.py, parts.join(", "));
        if returns_value(&f.def.body) {
            self.emit(format!("{place} = {call}[1]"));
        } else {
            self.emit(format!("{place} = {call}"));
        }
    }

    fn gen_mutating(&mut self, b: &str, h: &Ident, args: &[Arg], span: Span) {
        let pos = args.iter().find(|a| a.name.is_none()).map(|a| &a.value);
        let prep = |n: &str| args.iter().find(|a| a.name.as_ref().map_or(false, |x| x.name == n)).map(|a| &a.value);
        let miss = |g: &mut Gen, w: &str| g.err("T007", span, format!("تنقص «{}» كلمة «{w}».", h.name), "");
        match b {
            "append" => {
                let (Some(v), Some(l)) = (pos, prep(wn!(kw.to))) else { return miss(self, w!(kw.to)) };
                let ls = self.place_str(l).unwrap_or_else(|| self.exp(l, P_POST));
                let vs = self.stored(v, None);
                self.emit(format!("{ls}.append({vs})"));
            }
            "remove" => {
                let (Some(n), Some(l)) = (pos, prep(wn!(kw.from))) else { return miss(self, w!(kw.from)) };
                let ls = self.place_str(l).unwrap_or_else(|| self.exp(l, P_POST));
                match self.ty(l) {
                    Ty::Dict => {
                        let k = self.exp(n, P_TERN);
                        self.emit(format!("del {ls}[{k}]"));
                    }
                    Ty::List(_) => {
                        let i = self.index_of(&ls, n);
                        self.emit(format!("del {ls}[{i}]"));
                    }
                    _ => {
                        self.need("remove");
                        let k = self.exp(n, P_TERN);
                        self.emit(format!("_nahj_remove({ls}, {k})"));
                    }
                }
            }
            "sort" | "reverse" => {
                let Some(l) = pos else { return miss(self, w!(type.list)) };
                let ls = self.place_str(l).unwrap_or_else(|| self.exp(l, P_POST));
                self.emit(format!("{ls}.{}()", if b == "sort" { "sort" } else { "reverse" }));
            }
            _ => {
                // put
                let (Some(v), Some(d), Some(k)) = (pos, prep(wn!(kw.in)), prep(wn!(kw.at))) else { return miss(self, "في وعند") };
                let ds = self.place_str(d).unwrap_or_else(|| self.exp(d, P_POST));
                let vs = self.stored(v, None);
                match self.ty(d) {
                    Ty::Dict => {
                        let ks = self.exp(k, P_TERN);
                        self.emit(format!("{ds}[{ks}] = {vs}"));
                    }
                    Ty::List(_) => {
                        let i = self.index_of(&ds, k);
                        self.emit(format!("{ds}[{i}] = {vs}"));
                    }
                    _ => {
                        self.need("put");
                        let ks = self.exp(k, P_TERN);
                        self.emit(format!("_nahj_put({ds}, {ks}, {vs})"));
                    }
                }
            }
        }
    }

    fn gen_if(&mut self, branches: &[(Expr, Block)], else_block: &Option<Block>) {
        let (c0, b0) = &branches[0];
        let c = self.cond(c0);
        self.emit(format!("if {c}:"));
        self.body(b0);
        let mut nested = 0;
        for (c, b) in &branches[1..] {
            let mark = self.out.len();
            let cs = self.cond(c);
            let pre = self.out.split_off(mark);
            if pre.is_empty() {
                self.emit(format!("elif {cs}:"));
            } else {
                self.emit("else:");
                self.ind += 1;
                nested += 1;
                for p in pre {
                    self.out.push(format!("    {p}"));
                }
                self.emit(format!("if {cs}:"));
            }
            self.body(b);
        }
        if let Some(b) = else_block {
            self.emit("else:");
            self.body(b);
        }
        self.ind -= nested;
    }

    fn gen_for(&mut self, var: &Ident, iter: &Expr, body: &[Stmt]) {
        let header: String;
        let var_ty;
        let range_dir = match &iter.kind {
            ExprKind::Call { callee, args } if args.len() == 2 => match &callee.kind {
                ExprKind::Name(n) => crate::parser::range_direction(&n.name),
                _ => None,
            },
            _ => None,
        };
        if let Some(down) = range_dir {
            let ExprKind::Call { args, .. } = &iter.kind else { unreachable!() };
            var_ty = Ty::Int;
            let (a, b) = (&args[0].value, &args[1].value);
            if var.name == REPEAT_VAR {
                let n = self.i64_bound(b);
                header = format!("for _ in range({n}):");
                self.emit(header);
                self.body(body);
                return;
            }
            header = self.range_call(a, b, down);
        } else {
            let ty = self.ty(iter);
            var_ty = ty.elem();
            let it = self.letters(iter, P_OR);
            // Nahj iterates a snapshot: copy when the body mutates the list it walks over
            let root = place_root(iter).map(|r| canon(&r));
            header = match root {
                Some(r) if mutated_in(self, body).contains(&r) => format!("list({it})"),
                _ => it,
            };
        }
        self.push_scope();
        let (py, new) = self.declare(&var.name, true);
        let c = if new { self.emit_comment_suffix(&var.name) } else { String::new() };
        self.emit(format!("for {py} in {header}:{c}"));
        self.ind += 1;
        let mark = self.out.len();
        if !var_ty.is_scalar() && mutated_in(self, body).contains(&canon(&var.name)) {
            self.import("copy");
            self.emit(format!("{py} = copy.deepcopy({py})"));
        }
        self.gen_block(body);
        if self.out.len() == mark {
            self.emit("pass");
        }
        self.ind -= 1;
        self.pop_scope();
    }

    fn gen_lambda_def(&mut self, name: &Ident, params: &[Ident], body: &Expr, mutable: bool) {
        let mut caps = self.captures(params, body);
        let in_block = self.frames.len() > 1 || self.frames[0].scopes.len() > 1;
        let before = match self.resolve(&name.name).0 {
            Res::Var(v) => Some(v),
            Res::Fn(f) if in_block => {
                let py = self.fns[&f].py.clone();
                // the function itself, kept under its own name when the new variable takes that name
                let mut names = vec![];
                crate::interp::collect_names(body, &mut names);
                if names.iter().any(|n| canon(n) == canon(&name.name)) && !caps.iter().any(|c| c.0 == py) {
                    caps.push((py.clone(), py.clone()));
                }
                Some(VarInfo { py, mutable: false, depth: 0 })
            }
            _ => None,
        };
        let (py, new) = self.declare(&name.name, mutable);
        let c = if new { self.emit_comment_suffix(&name.name) } else { String::new() };
        self.frames.push(Frame::new(true));
        self.cur().used.extend(caps.iter().map(|c| c.0.clone()));
        if let Some(v) = before {
            // the body is older than the name it is bound to: there the name is still the outer variable or function
            if v.py != py || caps.iter().any(|c| c.0 == v.py) {
                self.cur().scopes.last_mut().unwrap().insert(name.name.clone(), v);
            }
        }
        let saved_nohoist = std::mem::replace(&mut self.nohoist, 0);
        let saved_inout = self.inout.take();
        let mut ps: Vec<String> = params
            .iter()
            .map(|p| {
                let (pp, _) = self.declare(&p.name, true);
                pp
            })
            .collect();
        ps.extend(caps.iter().map(|(c, v)| format!("{c}={v}")));
        let head_idx = self.out.len();
        self.emit(format!("def {py}({}):{c}", ps.join(", ")));
        self.ind += 1;
        let v = self.exp(body, P_TERN);
        self.emit(format!("return {v}"));
        self.ind -= 1;
        let _ = head_idx;
        self.frames.pop();
        self.nohoist = saved_nohoist;
        self.inout = saved_inout;
    }

    // ------------------------------------------------------------ functions

    /// The variables of the enclosing blocks and functions that a nested function uses (the globals stay live):
    /// (Nahj name, the variable, the keyword that holds its value, the value).
    fn fn_captures(&mut self, d: &FnDef, param_py: &[String]) -> Vec<(String, VarInfo, String, String)> {
        let mut out: Vec<(String, VarInfo, String, String)> = vec![];
        if self.frames.len() == 1 && self.frames[0].scopes.len() == 1 {
            return out;
        }
        let mut names = vec![];
        names_in_block(&d.body, &mut names);
        for e in d.requires.iter().chain(&d.ensures).chain(d.params.iter().filter_map(|p| p.default.as_ref())) {
            crate::interp::collect_names(e, &mut names);
        }
        for n in names {
            let (Res::Var(v), ar) = self.resolve(&n) else { continue };
            if d.params.iter().any(|p| p.name.name == ar || p.name.name == n) {
                continue;
            }
            // a name that only the top level has is a global: it stays live
            let local = self.frames.iter().enumerate().any(|(i, f)| f.scopes.iter().skip((i == 0) as usize).any(|s| s.contains_key(&ar)));
            if !local || out.iter().any(|c| c.0 == ar) {
                continue;
            }
            let mut py = v.py.clone();
            while param_py.contains(&py) || out.iter().any(|c| c.2 == py) {
                py.push_str("_c");
            }
            let value = self.captured_value(&ar, &v.py, d.name.span);
            out.push((ar, v, py, value));
        }
        out
    }

    fn gen_fn(&mut self, d: &FnDef, method_of: Option<&str>) {
        let (py, param_py): (String, Vec<String>) = match method_of {
            Some(t) => {
                let mg = self.types[t].methods[&d.name.name].clone();
                let mut used = self.module_bases.clone();
                let ps = d
                    .params
                    .iter()
                    .map(|p| {
                        let b = unique(translit(&p.name.name), &used);
                        used.insert(b.clone());
                        b
                    })
                    .collect();
                (mg.py, ps)
            }
            None => {
                let f = self.fns[&d.name.name].clone();
                (f.py, f.param_py)
            }
        };
        let key = if method_of.is_some() { format!("M::{}", d.name.name) } else { format!("F::{}", d.name.name) };
        let saved_scope = std::mem::replace(&mut self.scope_name, key);
        let saved_inout = self.inout.take();
        let saved_nohoist = std::mem::replace(&mut self.nohoist, 0);
        let mut local_mut = HashSet::new();
        self.mut_roots_block(&d.body, &mut local_mut);
        let caps = if method_of.is_none() { self.fn_captures(d, &param_py) } else { vec![] };
        let saved_mutated = std::mem::replace(&mut self.mutated, local_mut);
        self.frames.push(Frame::new(true));
        let inout_first = d.mutating && method_of.is_none() && d.params.first().map_or(false, |p| p.prep.is_none());
        let mut head: Vec<String> = vec![];
        if let Some(t) = method_of {
            head.push("self".to_string());
            self.declare_as(&format!("ال{t}"), "self", true);
            self.cur().params.insert("self".to_string());
        }
        let mut defaults_after: Vec<(String, Expr)> = vec![];
        let kw_from = kw_start(&d.params);
        for (pi, (p, pp)) in d.params.iter().zip(param_py.iter()).enumerate() {
            if kw_from == Some(pi) {
                head.push("*".to_string());
            }
            self.declare_as(&p.name.name, pp, true);
            self.cur().params.insert(pp.clone());
            match &p.default {
                Some(e) => match lit_default(e) {
                    Some(l) => head.push(format!("{pp}={l}")),
                    None => {
                        head.push(format!("{pp}=None"));
                        defaults_after.push((pp.clone(), e.clone()));
                    }
                },
                None => head.push(pp.clone()),
            }
        }
        if !caps.is_empty() && kw_from.is_none() {
            head.push("*".to_string());
        }
        for (ar, v, py, value) in caps {
            head.push(format!("{py}={value}"));
            let fr = self.cur();
            fr.used.insert(py.clone());
            fr.scopes.last_mut().unwrap().insert(ar, VarInfo { py, mutable: false, depth: v.depth });
        }
        if inout_first {
            self.inout = Some((param_py[0].clone(), returns_value(&d.body)));
        }
        // `يضمن`: a decorator, so every return is checked and the condition sees the arguments as they were passed
        if !self.opts.contest && !d.ensures.is_empty() {
            if d.mutating || !defaults_after.is_empty() {
                self.err("T005", d.span, concat!("«", w!(ctx.ensures), "» في هذه الدالة لا يمكن تحويلها إلى بايثون (دالة تعدّل وسيطها، أو قيمة افتراضية محسوبة)."), "احذف الشرط من الدالة قبل التحويل.");
            }
            let ar = w!(ctx.result);
            let mut result = "result".to_string();
            while head.iter().any(|h| h.split('=').next() == Some(result.as_str())) {
                result.push('_');
            }
            // in a scope of its own: the body must not see the condition's `النتيجة`
            self.push_scope();
            self.declare_as(ar, &result, false);
            let conds: Vec<String> = d.ensures.iter().map(|e| format!("({})", self.ex(e).0)).collect();
            self.pop_scope();
            self.need("ensures");
            let mut args = vec![result];
            args.extend(head.iter().cloned());
            self.emit(format!("@_nahj_ensures(lambda {}: {})", args.join(", "), conds.join(" and ")));
        }
        let c = self.emit_comment_suffix(&d.name.name);
        self.emit(format!("def {py}({}):{c}", head.join(", ")));
        self.ind += 1;
        let mark = self.out.len();
        // القيم الافتراضية المحسوبة أولًا: شرط «يشترط» قد يقرأها
        for (pp, e) in &defaults_after {
            let v = self.exp(e, P_TERN);
            self.emit(format!("if {pp} is None:"));
            self.emit(format!("    {pp} = {v}"));
        }
        if !self.opts.contest {
            for r in &d.requires {
                let (s, _) = self.ex(r);
                self.emit(format!("assert {s}"));
            }
        }
        for (i, (p, pp)) in d.params.iter().zip(param_py.iter()).enumerate() {
            if self.mutated.contains(&canon(&p.name.name)) && !(inout_first && i == 0) {
                self.import("copy");
                self.emit(format!("{pp} = copy.deepcopy({pp})"));
                self.cur().params.remove(pp);
            }
        }
        self.gen_block(&d.body);
        if let Some((p, hv)) = self.inout.clone() {
            if !matches!(d.body.last().map(|s| &s.kind), Some(StmtKind::Return(_))) {
                self.emit(if hv { format!("return None, {p}") } else { format!("return {p}") });
            }
        }
        if self.out.len() == mark {
            self.emit("pass");
        }
        self.ind -= 1;
        self.frames.pop();
        self.inout = saved_inout;
        self.nohoist = saved_nohoist;
        self.mutated = saved_mutated;
        self.scope_name = saved_scope;
    }

    fn field_ann(&mut self, f: &str) -> &'static str {
        let t = self.field_ty.get(f).cloned().unwrap_or(Ty::Unknown).fin();
        let a = ann_of(&t);
        if a == "Any" {
            self.import("Any");
        }
        a
    }

    fn show_marker(&mut self, ar_name: &str, fields: &[String], pass_needed: bool) {
        let fs: Vec<String> = fields
            .iter()
            .map(|f| {
                let a = self.names.attr(f);
                format!("({}, {})", py_str(f, '"'), py_str(&a, '"'))
            })
            .collect();
        let ftxt = if fs.is_empty() { "()".to_string() } else if fs.len() == 1 { format!("({},)", fs[0]) } else { format!("({})", fs.join(", ")) };
        self.emit(format!("\u{1}_n = {}\u{2}_f = {ftxt}\u{2}{}", py_str(ar_name, '"'), if pass_needed { "1" } else { "0" }));
    }

    fn gen_type(&mut self, t: &TypeDef) {
        let own = format!("ال{}", t.name.name);
        if t.of_enum || t.methods.iter().any(|m| m.recv != own || m.def.body.is_empty()) {
            let what = concat!("دوال نوع «", w!(kw.either), "» والأنواع «", wn!(ctx.like), "» لا تُحوّل إلى بايثون في هذه النسخة.");
            self.err("T006", t.name.span, what.to_string(), "");
            return;
        }
        let tg = self.types[&t.name.name].clone();
        self.import("dataclass");
        self.emit("@dataclass");
        let c = self.emit_comment_suffix(&t.name.name);
        self.emit(format!("class {}:{c}", tg.py));
        self.ind += 1;
        let names: Vec<String> = t.fields.iter().map(|f| f.name.name.clone()).collect();
        for f in &t.fields {
            let a = self.names.attr(&f.name.name);
            let ann = self.field_ann(&f.name.name);
            match &f.default {
                Some(d) => match lit_default(d) {
                    Some(l) => self.emit(format!("{a}: {ann} = {l}")),
                    None => {
                        self.import("field");
                        let v = self.exp(d, P_TERN);
                        self.emit(format!("{a}: {ann} = field(default_factory=lambda: {v})"));
                    }
                },
                None => self.emit(format!("{a}: {ann}")),
            }
        }
        self.show_marker(&t.name.name, &names, t.fields.is_empty() && t.methods.is_empty());
        for m in &t.methods {
            self.out.push(String::new());
            self.gen_fn(&m.def, Some(&t.name.name));
        }
        self.ind -= 1;
    }

    fn gen_enum(&mut self, e: &EnumDef) {
        self.import("dataclass");
        for v in &e.variants {
            let vg = self.variants[&v.name.name].iter().find(|x| x.enum_name == e.name.name).cloned().unwrap();
            self.emit("@dataclass");
            let c = self.emit_comment_suffix(&format!("{}.{}", e.name.name, v.name.name));
            self.emit(format!("class {}:{c}", vg.py));
            self.ind += 1;
            for f in &v.fields {
                let a = self.names.attr(&f.name.name);
                let ann = self.field_ann(&f.name.name);
                self.emit(format!("{a}: {ann}"));
            }
            let names: Vec<String> = v.fields.iter().map(|f| f.name.name.clone()).collect();
            self.show_marker(&v.name.name, &names, v.fields.is_empty());
            self.ind -= 1;
            self.out.push(String::new());
            self.out.push(String::new());
        }
        // drop the trailing blank lines (the caller adds them)
        while self.out.last().map_or(false, |l| l.is_empty()) {
            self.out.pop();
        }
    }

    // ------------------------------------------------------------ حسب

    fn variant_lookup(&self, path: &[Ident]) -> Option<VariantG> {
        let name = &path.last()?.name;
        let mut sp = vec![name.clone()];
        sp.extend(al_alts(name));
        for n in &sp {
            if let Some(vs) = self.variants.get(n) {
                if path.len() == 2 {
                    if let Some(v) = vs.iter().find(|v| v.enum_name == path[0].name) {
                        return Some(v.clone());
                    }
                }
                return vs.last().cloned();
            }
        }
        None
    }

    /// (python pattern, irrefutable)
    fn pattern(&mut self, p: &Pattern) -> (String, bool) {
        match p {
            Pattern::Wildcard(_) => ("_".to_string(), true),
            Pattern::Int(i, _) => (i.to_string(), false),
            Pattern::BigInt(i, _) => (i.to_string(), false),
            Pattern::Float(f, _) => (format!("{:?}", f), false),
            Pattern::Str(s, _) => (py_str(s, '"'), false),
            Pattern::Bool(b, _) => ((if *b { "True" } else { "False" }).to_string(), false),
            Pattern::Name(id) => {
                if id.name == "_" {
                    return ("_".to_string(), true);
                }
                if id.name == wn!(variant.none) {
                    self.need("option");
                    return ("Nothing()".to_string(), false);
                }
                if let Some(v) = self.variant_lookup(std::slice::from_ref(id)) {
                    return (format!("{}()", v.py), false);
                }
                let (py, _) = self.declare(&id.name, false);
                (py, true)
            }
            Pattern::List(ps, _) => {
                let v: Vec<String> = ps.iter().map(|x| self.pattern(x).0).collect();
                (format!("[{}]", v.join(", ")), false)
            }
            Pattern::Ctor { path, args, span } => {
                let last = fold(&path.last().unwrap().name);
                let builtin = match last.as_str() {
                    wpf!(kw.success) => Some(("Ok", "result")),
                    wpf!(kw.fail) => Some(("Err", "result")),
                    wpf!(variant.some) => Some(("Some", "option")),
                    _ => None,
                };
                if let (Some((cls, sec)), None) = (builtin, self.variant_lookup(path)) {
                    self.need(sec);
                    let subs: Vec<String> = args.iter().map(|a| self.pattern(a).0).collect();
                    return (format!("{cls}({})", subs.join(", ")), false);
                }
                let Some(v) = self.variant_lookup(path) else {
                    self.err("T005", *span, format!("لا يوجد في النوع اسم يطابق «{}».", path.last().unwrap().name), "اكتب اسمًا من الأسماء المعرّفة في تعريف النوع.");
                    return ("_".to_string(), false);
                };
                if args.len() == v.fields.len() {
                    let subs: Vec<String> = args.iter().map(|a| self.pattern(a).0).collect();
                    return (format!("{}({})", v.py, subs.join(", ")), false);
                }
                if args.len() == 1 {
                    return match &args[0] {
                        Pattern::Wildcard(_) => (format!("{}()", v.py), false),
                        Pattern::Name(id) => {
                            let (py, _) = self.declare(&id.name, false);
                            (format!("{}() as {py}", v.py), false)
                        }
                        _ => {
                            self.err("T005", *span, "هذا التركيب في برنامجك لا يمكن تحويله إلى بايثون.", "بسّط هذا الجزء أو اكتبه بتركيب آخر، وإن كان صحيحًا فأبلغ عن المشكلة.");
                            ("_".to_string(), false)
                        }
                    };
                }
                self.err("T005", *span, format!("عدد الأسماء المكتوبة بعد الحالة «{}» في النمط لا يطابق حقولها في تعريف النوع.", v.name), "اكتب اسم الحالة وحده، أو اكتب بعده أسماء بعدد حقولها.");
                ("_".to_string(), false)
            }
        }
    }

    fn gen_match(&mut self, scrut: &Expr, arms: &[MatchArm], _span: Span) {
        let s = self.exp(scrut, P_TERN);
        self.emit(format!("match {s}:"));
        self.ind += 1;
        let mut irrefutable = false;
        for (i, arm) in arms.iter().enumerate() {
            self.push_scope();
            let (p, irr) = self.pattern(&arm.pattern);
            if irr && i + 1 != arms.len() {
                self.err("T005", arm.span, "يجب أن تكون الحالة التي تطابق كل القيم آخر حالة عند التحويل إلى بايثون.", "");
            }
            irrefutable |= irr;
            self.emit(format!("case {p}:"));
            self.ind += 1;
            let mark = self.out.len();
            self.gen_block(&arm.body);
            if self.out.len() == mark {
                self.emit("pass");
            }
            self.ind -= 1;
            self.pop_scope();
        }
        if !irrefutable {
            self.emit("case _:");
            self.emit("    raise ValueError(\"لا توجد حالة مطابقة\")");
        }
        self.ind -= 1;
    }

    // ------------------------------------------------------------ assembly

    pub(super) fn assemble(&mut self) -> String {
        let prelude = prelude_text(&self.sections);
        let mut imports = StrSet::default();
        for i in self.imports.iter() {
            imports.insert(&match i.as_str() {
                "dataclass" => "from dataclasses import dataclass".to_string(),
                "field" => "from dataclasses import field".to_string(),
                "Any" => "from typing import Any".to_string(),
                other => format!("import {other}"),
            });
        }
        for (pat, imp) in [("sys.", "import sys"), ("math.", "import math")] {
            if prelude.contains(pat) {
                imports.insert(imp);
            }
        }
        let show = self.sections.contains("show") || prelude.contains("def _nahj_show");
        let fix = |lines: &[String]| -> Vec<String> {
            let mut out = vec![];
            for l in lines {
                if let Some(pos) = l.find('\u{1}') {
                    let indent = &l[..pos];
                    let rest = &l[pos + 1..];
                    let parts: Vec<&str> = rest.split('\u{2}').collect();
                    if show {
                        out.push(format!("{indent}{}", parts[0]));
                        out.push(format!("{indent}{}", parts[1]));
                    } else if parts.get(2) == Some(&"1") {
                        out.push(format!("{indent}pass"));
                    }
                } else {
                    out.push(l.clone());
                }
            }
            out
        };
        if self.recursive {
            imports.insert("import sys");
        }
        // always: the program prints Arabic, and a redirected stream on Windows would use the machine's code page
        imports.insert("import sys");
        let decls = fix(&self.decls);
        let mut main = fix(&self.main_lines);
        let mut s = String::new();
        s.push_str("# تحويل آلي من لغة نهج إلى بايثون 3.10+\n");
        for i in imports.iter() {
            s.push_str(i);
            s.push('\n');
        }
        if !imports.is_empty() {
            s.push_str("\n\n");
        }
        s.push_str("for _stream in (sys.stdin, sys.stdout, sys.stderr):\n    if hasattr(_stream, \"reconfigure\"):\n        _stream.reconfigure(encoding=\"utf-8\")\n\n\n");
        s.push_str(&prelude);
        if self.recursive {
            s.push_str("sys.setrecursionlimit(5000)\n\n\n");
        }
        if !decls.is_empty() {
            let d: Vec<String> = decls.iter().cloned().collect();
            s.push_str(d.join("\n").trim_end());
            s.push_str("\n\n\n");
        }
        if self.opts.contest && !self.reads_globals && main.iter().any(|l| !l.trim().is_empty()) {
            let wrapped: Vec<String> = main.iter().map(|l| if l.is_empty() { String::new() } else { format!("    {l}") }).collect();
            s.push_str("def main():\n");
            s.push_str(&wrapped.join("\n"));
            s.push_str("\n\n\nmain()\n");
        } else {
            while main.last().map_or(false, |l| l.is_empty()) {
                main.pop();
            }
            s.push_str(&main.join("\n"));
            s.push('\n');
        }
        s
    }
}

#[allow(unused)]
fn _unused(_: Member) {}
