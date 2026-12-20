//! Expressions, the application rule, relative clauses, literals, patterns, strings.

use super::*;

fn mk(kind: ExprKind, span: Span) -> Expr {
    Expr { kind, span }
}

fn mk_bin(op: BinOp, l: Expr, r: Expr) -> Expr {
    let span = l.span.to(r.span);
    mk(ExprKind::Binary { op, left: Box::new(l), right: Box::new(r) }, span)
}

impl<'s> Parser<'s> {
    // ----- expressions ----------------------------------------------------------

    /// Lowest precedence: `أو` chain (lambdas are atoms).
    pub(super) fn parse_expr(&mut self) -> PResult<Expr> {
        self.nested(|p| {
            let e = p.parse_or()?;
            if p.pipe_at(0) {
                p.parse_pipe_rest(e)
            } else {
                Ok(e)
            }
        })
    }

    /// `ثم` is the pipe only before a function name (or `قل`, or `التي`): `ثم` alone stays an ordinary name.
    pub(super) fn pipe_at(&self, n: usize) -> bool {
        !self.pipe_off && matches!(self.peek_at(n), Tok::Ident(w) if w == wn!(ctx.then)) && matches!(self.peek_at(n + 1), Tok::Ident(_) | Tok::Kw(Kw::Say | Kw::Who))
    }

    /// `قيمة ثم دالة ثم دالة`: the lowest precedence, left-associative; the value is the first argument of the next function.
    // the rare paths stay out of line: the recursion of `parse_expr` must keep a small stack frame (deep parentheses)
    #[inline(never)]
    fn parse_pipe_rest(&mut self, mut e: Expr) -> PResult<Expr> {
        let mut n = 0;
        while self.pipe_at(0) {
            self.bump();
            e = self.parse_pipe_step(e)?;
            n += 1;
            self.chain_guard(n)?;
        }
        if self.cmp_phrase().is_some() {
            return Err(self.compare_after_pipe());
        }
        Ok(e)
    }

    #[cold]
    #[inline(never)]
    fn compare_after_pipe(&mut self) -> Abort {
        let sp = self.cur_span();
        let d = Diagnostic::error("P031", sp, concat!("المقارنة بعد «", w!(ctx.then), "» تتطلب أقواسًا حول ما يسبقها."))
            .with_help(concat!("«", w!(ctx.then), "» تُنفّذ أخيرًا، فاكتب مثل (5 ", w!(ctx.then), " اسم_الخطوة) == 10."));
        self.error(d)
    }

    /// `قل` separates its items by itself (`و`, `،`), so a pipe after one of them could mean two things: ask for parentheses.
    #[cold]
    #[inline(never)]
    pub(super) fn say_pipe(&mut self) -> Abort {
        let sp = self.cur_span();
        let d = Diagnostic::error("P031", sp, concat!("«", w!(ctx.then), "» بعد «", w!(kw.say), "» تتطلب أقواسًا حول الأنبوب كله."))
            .with_help(concat!("اكتب مثل ", w!(kw.say), " (7 ", w!(ctx.then), " اسم_الخطوة)."));
        self.error(d)
    }

    #[inline(never)]
    fn parse_pipe_step(&mut self, input: Expr) -> PResult<Expr> {
        if self.at_kw(Kw::Who) {
            return self.parse_relative(input);
        }
        let head_at = self.pos;
        let head = self.bump();
        let name = match &head.tok {
            Tok::Ident(n) => n.clone(),
            _ => SAY_FN.to_string(),
        };
        let mut end = head.span;
        let mut args = vec![Arg { name: None, value: input }];
        while let Some(k) = self.arg_word_here() {
            self.note_taken(k, &name, head_at, &args);
            let psp = self.bump().span;
            let at = self.pos;
            let v = self.with_ctx(Ctx { no_preps: true, ..self.ctx }, |p| p.parse_value())?;
            self.note_value(&v, at, k);
            end = end.to(v.span);
            args.push(Arg { name: Some(ident_at(kw_name(k), psp)), value: v });
            self.chain_guard(args.len())?;
        }
        if self.atom_start_at(0) && !self.pipe_at(0) {
            let sp = self.cur_span();
            let d = Diagnostic::error("P031", sp, concat!("كتبت بعد «", w!(ctx.then), "» أكثر من اسم الدالة."))
                .with_help(concat!("اكتب اسم الدالة وحده، وللقيم الأخرى استعمل حروف الجر (", w!(kw.with), "، ", w!(kw.to), "، ", w!(kw.from), "): ق ", w!(ctx.then), " اسم_الخطوة ", w!(kw.with), " 5."));
            return Err(self.error(d));
        }
        Ok(Expr { kind: ExprKind::Call { callee: Box::new(name_expr(&name, head.span)), args }, span: head.span.to(end) })
    }

    /// `قيمة إذا شرط وإلا قيمة` (the value first; right-associative; only the chosen branch is evaluated). The `=` of the
    #[inline(never)]
    fn parse_cond_rest(&mut self, a: Expr) -> PResult<Expr> {
        let if_sp = self.bump().span;
        let old_cond = std::mem::replace(&mut self.in_cond, true);
        let old_ctx = std::mem::replace(&mut self.ctx, Ctx::default());
        let c = self.parse_or();
        self.in_cond = old_cond;
        self.ctx = old_ctx;
        let c = c?;
        if !self.at_kw(Kw::Else) {
            let sp = if_sp.to(c.span);
            let d = Diagnostic::error("P030", sp, concat!("ناقص «", w!(kw.else), "» بعد الشرط."))
                .with_help(concat!("يأخذ التعبير الشرطي قيمتين بصيغة «قيمة ", w!(kw.if), " شرط ", w!(kw.else), " قيمة» مثل ", w!(kw.say), " \"كبير\" ", w!(kw.if), " س > 5 ", w!(kw.else), " \"صغير\"."));
            return Err(self.error(d));
        }
        self.bump();
        let b = self.nested(|p| p.parse_or())?;
        let span = a.span.to(b.span);
        Ok(mk(ExprKind::Cond { cond: Box::new(c), then: Box::new(a), other: Box::new(b) }, span))
    }

    /// One item of a `و`-separated list (قل items, constructor fields, list/dict items).
    pub(super) fn parse_item(&mut self) -> PResult<Expr> {
        self.nested(|p| p.with_ctx(Ctx { item: true, ..Ctx::default() }, |p| p.parse_or()))
    }

    fn parse_or(&mut self) -> PResult<Expr> {
        let mut left = self.parse_and()?;
        let mut n = 0;
        while self.at_kw(Kw::Or) {
            self.bump();
            let right = self.parse_and()?;
            left = mk_bin(BinOp::Or, left, right);
            n += 1;
            self.chain_guard(n)?;
        }
        // `قيمة إذا شرط وإلا قيمة`: an `إذا` right after a value is the conditional expression (a statement starts with it, never follows a value)
        if self.at_kw(Kw::If) {
            return self.parse_cond_rest(left);
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> PResult<Expr> {
        let mut left = self.parse_not()?;
        let mut n = 0;
        while self.at_kw(Kw::And) && !self.ctx.item {
            self.bump();
            let right = self.parse_not()?;
            left = mk_bin(BinOp::And, left, right);
            n += 1;
            self.chain_guard(n)?;
        }
        Ok(left)
    }

    /// Prefix `ليس` (binds looser than comparisons).
    fn parse_not(&mut self) -> PResult<Expr> {
        let mut starts = vec![];
        while self.at_kw(Kw::Not) {
            starts.push(self.bump().span);
            self.chain_guard(starts.len())?;
        }
        let mut e = self.parse_cmp()?;
        for sp in starts.into_iter().rev() {
            let span = sp.to(e.span);
            e = mk(ExprKind::Unary { op: UnaryOp::Not, expr: Box::new(e) }, span);
        }
        Ok(e)
    }

    /// The comparison operator at the cursor (if any) and how many tokens it spans.
    fn cmp_op(&self) -> Option<(BinOp, usize)> {
        self.cmp_phrase().map(|(op, n, _)| (op, n))
    }

    /// Like `cmp_op`, plus the canonical (formatter) text of the phrase when it is made of words
    /// whose spelling is not decided by the keyword table alone (`اكثر من` -> `أكبر من`,
    /// `أكبر من أو يساوي` -> `لا يقل عن`, `ليس أقل من` -> `لا يقل عن`).
    #[inline(never)]
    fn cmp_phrase(&self) -> Option<(BinOp, usize, Option<String>)> {
        let word_kind = |n: usize| match self.peek_at(n) {
            Tok::Ident(w) if self.kw_at(n + 1, Kw::From) => config::comparison_word(w),
            _ => None,
        };
        let eq_word = |n: usize| match self.peek_at(n) {
            Tok::Kw(Kw::Equals) => Some(self.tok_norm(n)),
            _ => None,
        };
        Some(match self.peek() {
            Tok::EqEq => (BinOp::Eq, 1, None),
            Tok::Assign if self.in_cond => (BinOp::Eq, 1, None),
            Tok::NotEq => (BinOp::NotEq, 1, None),
            Tok::Lt => (BinOp::Lt, 1, None),
            Tok::LtEq => (BinOp::LtEq, 1, None),
            Tok::Gt => (BinOp::Gt, 1, None),
            Tok::GtEq => (BinOp::GtEq, 1, None),
            Tok::Kw(Kw::Equals) => (BinOp::Eq, 1, None),
            Tok::Kw(Kw::Within) => (BinOp::In, 1, None),
            Tok::Kw(Kw::No) => match self.peek_at(1) {
                Tok::Kw(Kw::Equals) => (BinOp::NotEq, 2, None),
                Tok::Kw(Kw::Less) if self.kw_at(2, Kw::About) => (BinOp::GtEq, 3, None),
                Tok::Kw(Kw::More) if self.kw_at(2, Kw::About) => (BinOp::LtEq, 3, None),
                _ => return None,
            },
            // `ع ليس ضمن ق`: not a member (the same as `ليس ع ضمن ق`)
            Tok::Kw(Kw::Not) if self.kw_at(1, Kw::Within) => (BinOp::In, 2, None),
            // `ليس أقل من` (= لا يقل عن) / `ليس أكثر من` (= لا يزيد عن)
            Tok::Kw(Kw::Not) => match word_kind(1) {
                Some(true) => (BinOp::LtEq, 3, Some(concat!(w!(kw.no), " ", w!(kw.more), " ", w!(kw.about)).to_string())),
                Some(false) => (BinOp::GtEq, 3, Some(concat!(w!(kw.no), " ", w!(kw.less), " ", w!(kw.about)).to_string())),
                None => return None,
            },
            // `أكبر من` / `أكثر من` and `أكبر من أو يساوي`; `أصغر من` / `أقل من` and `أصغر من أو يساوي`
            Tok::Ident(_) => match word_kind(0) {
                Some(greater) => {
                    let or_eq = if self.kw_at(2, Kw::Or) { eq_word(3) } else { None };
                    match (greater, or_eq) {
                        (true, None) => (BinOp::Gt, 2, Some(concat!(w!(cmp.greater), " ", w!(kw.from)).to_string())),
                        (false, None) => (BinOp::Lt, 2, Some(concat!(w!(cmp.smaller), " ", w!(kw.from)).to_string())),
                        (true, Some(eq)) => {
                            let v = if eq == wa!(kw.equals) { wa!(kw.less) } else { w!(kw.less) };
                            (BinOp::GtEq, 4, Some(format!("{kw_no} {v} {kw_about}", kw_no = w!(kw.no), kw_about = w!(kw.about))))
                        }
                        (false, Some(eq)) => {
                            let v = if eq == wa!(kw.equals) { wa!(kw.more) } else { w!(kw.more) };
                            (BinOp::LtEq, 4, Some(format!("{kw_no} {v} {kw_about}", kw_no = w!(kw.no), kw_about = w!(kw.about))))
                        }
                    }
                }
                None => return None,
            },
            _ => return None,
        })
    }

    /// Normalized spelling of the keyword token at offset `n` (for agreement forms).
    fn tok_norm(&self, n: usize) -> String {
        let sp = self.tok(n).span;
        self.text_of(sp).map(|t| lexer::normalize_ident(&t)).unwrap_or_default()
    }

    /// Consume a comparison phrase of `n` tokens, remembering a formatter edit when the
    /// written text differs from the canonical phrase.
    fn bump_cmp(&mut self, n: usize, canon: Option<String>) -> Span {
        let sp = self.bump_n(n);
        if let (Some(canon), Some(text)) = (canon, self.text_of(sp)) {
            if text != canon && !text.contains('\n') && !text.contains("--") && !text.contains('#') {
                self.edits.push((sp, canon));
            }
        }
        sp
    }

    /// Comparisons are non-associative.
    fn parse_cmp(&mut self) -> PResult<Expr> {
        let left = self.parse_additive()?;
        let Some((op, n, canon)) = self.cmp_phrase() else {
            return Ok(left);
        };
        let op1_span = self.bump_cmp(n, canon);
        self.cmp_sites.push((op1_span, op));
        let right = self.parse_additive()?;
        if self.cmp_op().is_some() {
            return Err(self.chained_comparison(left, op1_span, right));
        }
        Ok(mk_cmp(op, n, left, right))
    }

    /// Consume `n` tokens; the span covering them.
    fn bump_n(&mut self, n: usize) -> Span {
        let mut sp = self.bump().span;
        for _ in 1..n {
            sp = sp.to(self.bump().span);
        }
        sp
    }

    #[cold]
    #[inline(never)]
    fn chained_comparison(&mut self, left: Expr, op1_span: Span, right: Expr) -> Abort {
        let (n, canon) = self.cmp_phrase().map_or((1, None), |c| (c.1, c.2));
        let op2_span = self.bump_cmp(n, canon);
        let mark = self.errors.len();
        let third = self.parse_additive();
        self.errors.truncate(mark);
        let mut d = Diagnostic::error(
            "P010",
            left.span.to(op2_span),
            concat!("لا يمكنك تسلسل مقارنتين هكذا (أ ", w!(cmp.smaller), " ", w!(kw.from), " ب ", w!(cmp.smaller), " ", w!(kw.from), " ج)."),
        )
        .with_help(concat!("اكتب كل مقارنة على حدة. للتحقّق من وقوع ب بين أ وج، اكتب مقارنتين بينهما «", w!(kw.and), "»."));
        if let Ok(t) = &third {
            if let (Some(a), Some(o1), Some(b), Some(o2), Some(c)) = (
                self.text_of(left.span),
                self.text_of(op1_span),
                self.text_of(right.span),
                self.text_of(op2_span),
                self.text_of(t.span),
            ) {
                d = d.with_suggestion(format!("{a} {o1} {b} و {b} {o2} {c}"));
            }
        }
        self.error(d)
    }

    /// `+ -` level (also used for prepositional argument values and range bounds).
    pub(super) fn parse_additive(&mut self) -> PResult<Expr> {
        let mut left = self.parse_mul()?;
        let mut n = 0;
        loop {
            let op = match self.peek() {
                Tok::Plus => BinOp::Add,
                Tok::Minus => BinOp::Sub,
                Tok::Ident(_) => match self.word_operator(0) {
                    Some(op @ (BinOp::Add | BinOp::Sub)) => op,
                    _ => break,
                },
                _ => break,
            };
            self.bump();
            let right = self.parse_mul()?;
            left = mk_bin(op, left, right);
            n += 1;
            self.chain_guard(n)?;
        }
        Ok(left)
    }

    fn parse_mul(&mut self) -> PResult<Expr> {
        let mut left = self.parse_neg()?;
        let mut n = 0;
        loop {
            let op = match self.peek() {
                Tok::Star => BinOp::Mul,
                Tok::Slash => BinOp::Div,
                Tok::SlashSlash => BinOp::IntDiv,
                Tok::Percent => BinOp::Mod,
                Tok::Ident(_) => match self.word_operator(0) {
                    Some(op @ (BinOp::Mul | BinOp::Div)) => op,
                    _ => break,
                },
                _ => break,
            };
            self.bump();
            let right = self.parse_neg()?;
            left = mk_bin(op, left, right);
            n += 1;
            self.chain_guard(n)?;
        }
        Ok(left)
    }

    /// Prefix `-` (looser than `^`: `-2^2` = `-(2^2)`).
    fn parse_neg(&mut self) -> PResult<Expr> {
        let mut starts = vec![];
        while self.at(&Tok::Minus) {
            starts.push(self.bump().span);
            self.chain_guard(starts.len())?;
        }
        let mut e = self.parse_pow()?;
        for sp in starts.into_iter().rev() {
            let span = sp.to(e.span);
            e = mk(ExprKind::Unary { op: UnaryOp::Neg, expr: Box::new(e) }, span);
        }
        Ok(e)
    }

    /// `^` (also `**` and `أس`) is right-associative; its right side may start with a unary minus.
    fn parse_pow(&mut self) -> PResult<Expr> {
        let base = self.parse_fallback()?;
        if self.at(&Tok::Caret) || matches!(self.word_operator(0), Some(BinOp::Pow)) {
            self.bump();
            let exp = self.nested(|p| p.parse_neg())?;
            return Ok(mk_bin(BinOp::Pow, base, exp));
        }
        Ok(base)
    }

    /// `X عند الفشل Y`.
    fn parse_fallback(&mut self) -> PResult<Expr> {
        let mut e = self.parse_app(true)?;
        let mut n = 0;
        // داخل قيمة حرف جر لا نقرأها: تلحق بالتطبيق كله بعد انتهاء وسائطه
        while !self.ctx.prep_arg && self.at_kw(Kw::At) && self.ident_is(1, wn!(ctx.failure)) {
            let sp = self.bump_n(2);
            let y = self.parse_signed(true)?;
            e = call_expr(FALLBACK_FN, sp, vec![e, y]);
            n += 1;
            self.chain_guard(n)?;
        }
        Ok(e)
    }

    /// The operand of a word that takes one (`حاول`, `نجاح`, `فشل`, `عند الفشل`): a `-` there is the sign of the operand.
    #[inline(never)]
    fn parse_signed(&mut self, allow_preps: bool) -> PResult<Expr> {
        if !self.at(&Tok::Minus) {
            return self.parse_app(allow_preps);
        }
        let sp = self.bump().span;
        let e = self.nested(|p| p.parse_signed(allow_preps))?;
        let span = sp.to(e.span);
        Ok(mk(ExprKind::Unary { op: UnaryOp::Neg, expr: Box::new(e) }, span))
    }

    // ----- application ------------------------------------------------------------

    /// Can the token at offset `n` start an atom (the argument of an application)?
    pub(super) fn atom_start_at(&self, n: usize) -> bool {
        match self.peek_at(n) {
            Tok::Ident(name) => {
                name != wn!(ctx.is) && !(config::comparison_word(name).is_some() && self.kw_at(n + 1, Kw::From)) && !self.pipe_at(n) && self.word_operator(n).is_none()
            }
            Tok::Int(_) | Tok::BigInt(_) | Tok::Float(_) | Tok::Str(_) | Tok::LParen => true,
            Tok::LBracket => !self.index_at(n),
            Tok::Kw(Kw::True | Kw::False | Kw::List | Kw::Dict | Kw::Success | Kw::Fail | Kw::Try) => true,
            Tok::Kw(Kw::No) => self.ident_is(n + 1, wn!(ctx.nothing)),
            _ => false,
        }
    }

    /// The preposition at the cursor, if it starts a prepositional argument.
    pub(super) fn prep_here(&self) -> Option<Kw> {
        match self.peek() {
            Tok::Kw(k) if is_prep(*k) => {
                if *k == Kw::At && self.ident_is(1, wn!(ctx.failure)) {
                    None
                } else {
                    Some(*k)
                }
            }
            _ => None,
        }
    }

    /// At a known function name followed by a `-` that is separated from the name and stuck to a number: `مطلق -3`.
    fn neg_arg(&self) -> bool {
        let Tok::Ident(name) = self.peek() else { return false };
        matches!(self.peek_at(1), Tok::Minus)
            && matches!(self.peek_at(2), Tok::Int(_) | Tok::BigInt(_) | Tok::Float(_))
            && self.tok(0).span.end < self.tok(1).span.start
            && self.tok(1).span.end == self.tok(2).span.start
            && self.names_function(name, self.pos)
    }

    /// Is `name`, written at the token `i`, a function there (not hidden by a closer name)?
    #[inline(never)]
    pub(super) fn names_function(&self, name: &str, i: usize) -> bool {
        let name = crate::value::fold_name(name);
        let at = self.toks.get(i).map_or(0, |t| t.span.start);
        self.fns.contains(&name) && !self.shadowed.iter().any(|(n, from, to)| *n == name && *from <= at && at <= *to)
    }

    // both apart and never inlined: the expression functions are on every level of a deep program (a 1 MB stack)
    #[inline(never)]
    fn fn_value_here(&self) -> bool {
        !self.fn_word_taken && matches!(self.peek(), Tok::Ident(n) if matches!(n.as_str(), wp!(hint.function))) && matches!(self.peek_at(1), Tok::Ident(_))
    }

    /// `دالة اسم`: the function itself, not what it returns (a bare name of a function without parameters calls it).
    #[inline(never)]
    fn parse_fn_value(&mut self) -> PResult<Expr> {
        let span = self.bump().span;
        let target = self.expect_ident("اسم الدالة")?;
        let object = Box::new(mk(ExprKind::Name(target.clone()), target.span));
        let marker = Ident { name: FN_VALUE.to_string(), span };
        Ok(mk(ExprKind::Field { object, name: marker }, span.to(target.span)))
    }

    fn is_head(&self, allow_preps: bool) -> bool {
        let Tok::Ident(name) = self.peek() else { return false };
        // `دالة اسم` is an atom (the function itself), not an application of `دالة`
        if (has_article(name) && !self.article_fn(name, self.pos)) || self.fn_value_here() {
            return false;
        }
        if self.atom_start_at(1) || self.neg_arg() {
            return true;
        }
        let &Tok::Kw(k) = self.peek_at(1) else { return false };
        // a name with the article followed by a preposition only: a call when that preposition is one of the function's own
        // (`الفرق من أ إلى ب`); otherwise the function as a value, and the preposition belongs to the call around it
        // (`اخدم قاموس "/" هو الرئيسية على 8080`)
        is_prep(k)
            && (!has_article(name) || self.slots_of(name, self.pos).is_some_and(|s| s & binding::bit(k) != 0))
            && !(k == Kw::At && self.ident_is(2, wn!(ctx.failure)))
            && (allow_preps || !self.ctx.closed && !self.old_rule() && self.inner_takes(name, self.pos, &[], k, 1))
    }

    /// The value of a preposition: an atom or an application, with its sign; arithmetic after it applies to the whole
    /// application. (0.1 read a whole arithmetic expression here.)
    #[inline(never)]
    fn parse_value(&mut self) -> PResult<Expr> {
        if self.old_rule() {
            return self.parse_additive();
        }
        let mut starts = vec![];
        while self.at(&Tok::Minus) {
            starts.push(self.bump().span);
            self.chain_guard(starts.len())?;
        }
        let mut e = self.parse_fallback()?;
        for sp in starts.into_iter().rev() {
            let span = sp.to(e.span);
            e = mk(ExprKind::Unary { op: UnaryOp::Neg, expr: Box::new(e) }, span);
        }
        Ok(e)
    }

    /// Application (`اسم صاحب الكتاب`, `كافئ س مع 5`) or a plain atom.
    pub(super) fn parse_app(&mut self, allow_preps: bool) -> PResult<Expr> {
        let allow = allow_preps && !self.ctx.no_preps;
        let at = self.pos;
        let e = if self.is_head(allow) { self.nested(|p| p.parse_app_head(allow)) } else { self.parse_atom_rel() };
        match &e {
            Ok(e) if !allow => self.note_inner(e, at),
            _ => {}
        }
        e
    }

    fn parse_app_head(&mut self, allow: bool) -> PResult<Expr> {
        let neg = self.neg_arg();
        let head_at = self.pos;
        let head = self.bump();
        let Tok::Ident(name) = head.tok else { return Err(Abort) };
        let callee = name_expr(&name, head.span);
        let mut args = vec![];
        let mut end = head.span;
        // `ف(أ، ب)`: the parentheses held the whole argument list
        let mut listed_call = false;
        // the first argument was a group in parentheses: a comma after it is the caller's (the next item), not another argument
        let mut grouped = false;
        let first_at = self.pos;
        if neg {
            let sp = self.bump().span;
            let a = self.parse_atom()?;
            let span = sp.to(a.span);
            end = end.to(span);
            let value = mk(ExprKind::Unary { op: UnaryOp::Neg, expr: Box::new(a) }, span);
            args.push(Arg { name: None, value });
        } else if self.at(&Tok::LParen) {
            let (span, many) = self.parse_paren_args(&mut args, &name)?;
            end = end.to(span);
            listed_call = many;
            grouped = true;
            if many {
                self.listed_slots(&name, head_at, &mut args)?;
            }
        } else if self.atom_start_at(0) {
            let a = self.parse_app(false)?;
            end = end.to(a.span);
            args.push(Arg { name: None, value: a });
        }
        // an operator after the first argument: the argument may be a whole expression that a preposition of this head closes
        if !listed_call && !args.is_empty() {
            let first = args.pop().map(|a| a.value).unwrap_or_else(|| unreachable!());
            let first = self.widen(first, first_at, &name, head_at, &args, None, allow);
            end = end.to(first.span);
            args.push(Arg { name: None, value: first });
        }
        loop {
            let k = if allow {
                let Some(k) = self.arg_word_here() else { break };
                if grouped && self.at(&Tok::Comma) {
                    break;
                }
                self.note_taken(k, &name, head_at, &args);
                k
            } else {
                // an inner head takes only the empty slots of its own (`parser/binding.rs`); 0.1 gave it none
                match self.prep_here() {
                    Some(k) if !self.ctx.closed && !self.old_rule() && self.inner_takes(&name, head_at, &args, k, 0) => k,
                    _ => break,
                }
            };
            let psp = self.bump().span;
            let at = self.pos;
            let v = self.with_ctx(Ctx { no_preps: true, prep_arg: true, ..self.ctx }, |p| p.parse_value())?;
            // 0.1 read the arithmetic after the value as part of it: nothing differs where the closed argument reads the same
            if !self.keeps_value(&name, head_at, &args, kw_name(k), allow) {
                self.note_value(&v, at, k);
            }
            let v = self.widen(v, at, &name, head_at, &args, Some(kw_name(k)), allow);
            end = end.to(v.span);
            args.push(Arg { name: Some(ident_at(kw_name(k), psp)), value: v });
            self.chain_guard(args.len())?;
        }
        let call = mk(ExprKind::Call { callee: Box::new(callee), args }, head.span.to(end));
        if listed_call && (self.at(&Tok::Bang) || self.index_at(0)) {
            return self.parse_postfix(call);
        }
        Ok(call)
    }

    /// An arithmetic or comparison operator at the cursor.
    fn binop_here(&self) -> bool {
        matches!(self.peek(), Tok::Plus | Tok::Minus | Tok::Star | Tok::Slash | Tok::SlashSlash | Tok::Percent | Tok::Caret)
            || self.word_operator(0).is_some()
            || self.cmp_phrase().is_some()
    }

    /// The argument `v` of the head `name` (written at the token `head_at`; `args` come before it, `own` is its preposition,
    /// `None` for the first), which was read from the token `start` as an atom or an application and is followed by an
    /// operator: if the whole expression of the comparison level from `start` ends at a preposition this head takes, that
    /// expression is the argument (`أضف س * 10 إلى ق`). The last argument of a head that is a whole statement reaches to
    /// the end of the statement (`ضع 0 في ق عند ي + 1`). Otherwise `v` stays as it was. Unknown heads never extend.
    #[inline(never)]
    fn widen(&mut self, v: Expr, start: usize, name: &str, head_at: usize, args: &[Arg], own: Option<&str>, outer: bool) -> Expr {
        if self.ctx.closed || self.old_rule() || !self.binop_here() {
            return v;
        }
        let whole = outer && own.is_some() && self.stmt_start == Some(head_at) && self.is_command(name);
        if !whole && !self.prep_ahead() {
            return v;
        }
        let kept = (self.pos, self.last);
        let marks = (self.errors.len(), self.edits.len(), self.cmp_sites.len(), self.brackets.len());
        self.pos = start;
        let r = self.with_ctx(Ctx { no_preps: true, prep_arg: true, ..self.ctx }, |p| p.parse_cmp());
        if let Ok(e) = r {
            let closed = match self.prep_here() {
                Some(k) => self.closes(name, head_at, args, own, k, outer),
                None => false,
            } || whole && self.at_end_of_stmt();
            if closed {
                return e;
            }
        }
        (self.pos, self.last) = kept;
        self.errors.truncate(marks.0);
        self.edits.truncate(marks.1);
        self.cmp_sites.truncate(marks.2);
        self.brackets.truncate(marks.3);
        v
    }

    /// 0.1 read the value of a preposition as far as the arithmetic goes: where the closed argument (or the last argument of a
    /// whole statement) reads the same, the line does not change.
    #[inline(never)]
    fn keeps_value(&self, name: &str, head_at: usize, args: &[Arg], own: &str, outer: bool) -> bool {
        self.old_rule()
            && (self.prep_here().map_or(false, |k| self.closes(name, head_at, args, Some(own), k, outer))
                || outer && self.stmt_start == Some(head_at) && self.at_end_of_stmt())
    }

    /// The parenthesised group right after a function name. Without a comma it is the one first argument, as it always was
    /// (so `ف (س) * 2` keeps its reading). With commas it is the argument list: `ف(أ، ب)` is `ف أ مع ب`.
    #[inline(never)]
    fn parse_paren_args(&mut self, args: &mut Vec<Arg>, name: &str) -> PResult<(Span, bool)> {
        let open = self.bump().span;
        self.brackets.push(('(', open));
        let inside = Ctx { listed: true, ..Ctx::default() };
        let first = self.with_ctx(inside, |p| p.parse_expr())?;
        if matches!(self.peek(), Tok::Kw(k) if is_prep(*k)) {
            return Err(self.prep_in_parens(name, open));
        }
        if !self.at(&Tok::Comma) {
            let close = self.expect_close(Tok::RParen)?;
            let mut e = mk(first.kind, open.to(close));
            if self.at(&Tok::Bang) || self.index_at(0) {
                e = self.parse_postfix(e)?;
            }
            let mut n = 0;
            while self.at_kw(Kw::Who) {
                e = self.parse_relative(e)?;
                n += 1;
                self.chain_guard(n)?;
            }
            let span = e.span;
            args.push(Arg { name: None, value: e });
            return Ok((span, false));
        }
        args.push(Arg { name: None, value: first });
        while self.at(&Tok::Comma) {
            let comma = self.bump().span;
            let value = self.with_ctx(inside, |p| p.parse_expr())?;
            args.push(Arg { name: Some(ident_at(kw_name(Kw::With), comma)), value });
            self.chain_guard(args.len())?;
        }
        let close = self.expect_close(Tok::RParen)?;
        Ok((close, true))
    }

    /// `ف(أ مع ب)`: the arguments with prepositions are written without brackets, and the brackets hold them separated by commas.
    #[cold]
    #[inline(never)]
    fn prep_in_parens(&mut self, name: &str, open: Span) -> Abort {
        let sp = self.cur_span();
        let mut d = Diagnostic::error("P001", sp, "كلمة الربط لا تُكتب داخل أقواس النداء، فالأقواس تضم الوسائط مفصولة بـ«،».")
            .with_help(format!("اكتب الوسائط بحروف الجر بلا أقواس، أو افصل بينها بفاصلة داخل الأقواس مثل: {name}(1، 2)."));
        // the line with the brackets taken off: `ف(أ مع ب)` is `ف أ مع ب`
        if let (Some(src), Some(close)) = (self.src, self.matching_paren(open)) {
            let ls = src[..open.start as usize].rfind('\n').map_or(0, |n| n + 1);
            let le = src[close.end as usize..].find('\n').map_or(src.len(), |n| close.end as usize + n);
            let fixed = format!("{} {}{}", &src[ls..open.start as usize], &src[open.end as usize..close.start as usize], &src[close.end as usize..le]);
            if !name.is_empty() {
                d = d.with_suggestion(fixed.trim().to_string());
            }
        }
        self.error(d)
    }

    /// The `)` that closes the `(` at `open`.
    fn matching_paren(&self, open: Span) -> Option<Span> {
        let mut depth = 0i32;
        for t in self.toks.iter().skip_while(|t| t.span.start < open.start) {
            match t.tok {
                Tok::LParen => depth += 1,
                Tok::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(t.span);
                    }
                }
                Tok::Newline | Tok::Eof => return None,
                _ => {}
            }
        }
        None
    }

    /// The commas of `ف(أ، ب، ج)` stand for «مع» (the first one after the first argument). A function with no «مع» slot takes
    /// them one by one into its own: a single slot (`عنصر(1، ق)` is `عنصر 1 من ق`), or the slots of its header in the order it
    /// writes them. A built-in with several of them has no order the parser knows, so the line is refused with the way to write it.
    #[inline(never)]
    fn listed_slots(&mut self, name: &str, head_at: usize, args: &mut [Arg]) -> PResult<()> {
        let Some(slots) = self.slots_of(name, head_at) else { return Ok(()) };
        if slots & bit(Kw::With) != 0 {
            return Ok(());
        }
        let folded = crate::value::fold_name(name);
        let mut preps: Vec<Kw> = vec![];
        for (n, order) in &self.names.user_order {
            if *n == folded {
                for k in order {
                    if !preps.contains(k) {
                        preps.push(*k);
                    }
                }
            }
        }
        if preps.is_empty() {
            preps = [Kw::From, Kw::To, Kw::On, Kw::In, Kw::At, Kw::About].into_iter().filter(|k| slots & bit(*k) != 0).collect();
        }
        match preps.len() {
            0 => Ok(()),
            n if n == 1 || preps_known_order(&self.names, &folded) => {
                for (i, a) in args.iter_mut().skip(1).enumerate() {
                    if let Some(id) = &mut a.name {
                        id.name = kw_name(preps[i.min(preps.len() - 1)]).to_string();
                    }
                }
                Ok(())
            }
            _ => {
                let sp = args.get(1).and_then(|a| a.name.as_ref()).map_or(self.last, |n| n.span);
                let names: Vec<&str> = preps.iter().map(|k| kw_name(*k)).collect();
                let d = Diagnostic::error("P001", sp, format!("«{name}» لا تأخذ «{}» بين أقواس النداء، فلكل وسيط فيها حرف جر.", kw_name(Kw::With)))
                    .with_help(format!("اكتب كل وسيط بعد حرف الجر الخاص به بلا أقواس مثل: {name} قيمة {}. حروف الجر: {}.", names.iter().map(|n| format!("{n} قيمة")).collect::<Vec<_>>().join(" "), names.join("، ")));
                Err(self.error(d))
            }
        }
    }

    /// The word that starts one more argument: a preposition, or a comma standing for «مع» (`ناند صح، خطأ`). Where commas
    /// already separate something (the items of `قل` or a list, the arguments inside parentheses) they keep that meaning.
    fn arg_word_here(&self) -> Option<Kw> {
        self.prep_here().or_else(|| {
            let comma = !self.ctx.item
                && !self.ctx.listed
                && self.at(&Tok::Comma)
                && (self.atom_start_at(1) || matches!(self.peek_at(1), Tok::Minus));
            comma.then_some(Kw::With)
        })
    }

    /// Atom followed by optional relative clauses (`العلامات التي لا تقل عن 80`).
    fn parse_atom_rel(&mut self) -> PResult<Expr> {
        let mut e = self.parse_atom()?;
        let mut n = 0;
        while self.at_kw(Kw::Who) {
            e = self.parse_relative(e)?;
            n += 1;
            self.chain_guard(n)?;
        }
        Ok(e)
    }

    fn parse_relative(&mut self, list: Expr) -> PResult<Expr> {
        let who = self.bump().span;
        let body = self.parse_rel_or(who)?;
        let param = ident_at(FILTER_PARAM, who);
        let span = body.span;
        let lambda = mk(ExprKind::Lambda { params: vec![param], body: Box::new(body) }, span);
        Ok(call_expr(FILTER_FN, who, vec![list, lambda]))
    }

    /// The conditions after `التي`: `COND و COND أو COND` (`و` binds tighter, as in `إذا`).
    fn parse_rel_or(&mut self, who: Span) -> PResult<Expr> {
        let mut left = self.parse_rel_and(who)?;
        let mut n = 0;
        while self.at_kw(Kw::Or) && self.rel_continues(true) {
            self.bump();
            let right = self.parse_rel_and(who)?;
            left = mk_bin(BinOp::Or, left, right);
            n += 1;
            self.chain_guard(n)?;
        }
        Ok(left)
    }

    fn parse_rel_and(&mut self, who: Span) -> PResult<Expr> {
        let mut left = self.parse_rel_cond(who)?;
        let mut n = 0;
        while self.at_kw(Kw::And) && self.rel_continues(!self.ctx.item) {
            self.bump();
            let right = self.parse_rel_cond(who)?;
            left = mk_bin(BinOp::And, left, right);
            n += 1;
            self.chain_guard(n)?;
        }
        Ok(left)
    }

    /// At `و` / `أو` after a condition of `التي`: does another condition follow? A comparison phrase always is one; a bare
    /// predicate name (or `ليس NAME`) only where `names` says so (a `و` in an item list separates items) and only when it
    /// stands alone: nothing after it makes it an application, an operand or the left side of a comparison.
    fn rel_continues(&mut self, names: bool) -> bool {
        let at = self.pos;
        self.pos += 1;
        let mut yes = self.cmp_phrase().is_some();
        if !yes && names {
            if self.at_kw(Kw::Not) {
                self.pos += 1;
            }
            if matches!(self.peek(), Tok::Ident(_)) && !self.atom_start_at(1) {
                self.pos += 1;
                yes = self.cmp_phrase().is_none()
                    && self.word_operator(0).is_none()
                    && !matches!(self.peek(), Tok::Plus | Tok::Minus | Tok::Star | Tok::Slash | Tok::SlashSlash | Tok::Percent | Tok::Caret);
            }
        }
        self.pos = at;
        yes
    }

    fn parse_rel_cond(&mut self, who: Span) -> PResult<Expr> {
        let elem = |sp: Span| name_expr(FILTER_PARAM, sp);
        let not = if self.at_kw(Kw::Not) && (self.cmp_phrase().is_none() || self.kw_at(1, Kw::Within)) { Some(self.bump().span) } else { None };
        let body = if let Some((op, n, canon)) = self.cmp_phrase() {
            self.bump_cmp(n, canon);
            let ctx = Ctx { no_preps: false, ..self.ctx };
            let rhs = self.nested(|p| p.with_ctx(ctx, |p| p.parse_additive()))?;
            mk_bin(op, elem(who), rhs)
        } else if let Tok::Ident(name) = self.peek().clone() {
            let sp = self.bump().span;
            call_expr(&name, sp, vec![elem(sp)])
        } else if self.at(&Tok::LParen) {
            // a function value between brackets, applied to the element: `ب التي (ن يعطي ن > 5)`
            let f = self.parse_atom()?;
            if !matches!(f.kind, ExprKind::Lambda { .. } | ExprKind::Name(_)) {
                let d = Diagnostic::error("P001", f.span, concat!("كان المتوقع بعد «", w!(kw.who), "» دالة بين قوسين."))
                    .with_help(concat!("اكتب الشرط دالة (ن ", w!(kw.gives), " ن > 5)، أو مقارنة بلا أقواس مثل ", w!(kw.who), " ", w!(kw.no), " ", wa!(kw.less), " ", w!(kw.about), " 5."));
                return Err(self.error(d));
            }
            let sp = f.span;
            Expr { kind: ExprKind::Call { callee: Box::new(f), args: vec![Arg { name: None, value: elem(sp) }] }, span: sp }
        } else {
            return Err(self.unexpected(concat!("مقارنة (", w!(kw.no), " ", wa!(kw.less), " ", w!(kw.about), " 80) أو اسم دالة بعد «", w!(kw.who), "»")));
        };
        Ok(match not {
            Some(sp) => {
                let span = sp.to(body.span);
                mk(ExprKind::Unary { op: UnaryOp::Not, expr: Box::new(body) }, span)
            }
            None => body,
        })
    }

    // ----- atoms ------------------------------------------------------------------

    /// An atom and its postfix `!` (the factorial: `5!`, `ن!`, `(ن - 1)!`, `ن!!`): the hidden built-in `%مضروب`, so a variable
    /// the program calls `مضروب` cannot change what `!` means.
    #[inline(always)]
    fn parse_atom(&mut self) -> PResult<Expr> {
        let e = self.parse_atom_inner()?;
        if self.at(&Tok::Bang) || self.at(&Tok::LBracket) {
            return self.parse_postfix(e);
        }
        Ok(e)
    }

    /// Is the token `n` tokens after the cursor a `[` stuck to the value before it (`ق[1]`)? After a blank it starts a list.
    pub(super) fn index_at(&self, n: usize) -> bool {
        let i = self.pos + n;
        if !matches!(self.toks.get(i).map(|t| &t.tok), Some(Tok::LBracket)) || i == 0 {
            return false;
        }
        let before = &self.toks[i - 1];
        before.span.end == self.toks[i].span.start
            && matches!(before.tok, Tok::Ident(_) | Tok::Int(_) | Tok::BigInt(_) | Tok::Float(_) | Tok::Str(_) | Tok::RParen | Tok::RBracket | Tok::Kw(Kw::True | Kw::False))
    }

    /// The offset after the index brackets that start at the offset `n`.
    pub(super) fn after_indexes(&self, mut n: usize) -> usize {
        while self.index_at(n) {
            let mut depth = 0usize;
            loop {
                match self.peek_at(n) {
                    Tok::LBracket => depth += 1,
                    Tok::RBracket => depth -= 1,
                    Tok::Eof | Tok::Newline => return n,
                    _ => {}
                }
                n += 1;
                if depth == 0 {
                    break;
                }
            }
        }
        n
    }

    /// The indexes and factorials stuck behind a value, in the order written.
    #[inline(never)]
    fn parse_postfix(&mut self, mut e: Expr) -> PResult<Expr> {
        let mut n = 0;
        loop {
            if self.at(&Tok::Bang) {
                e = self.parse_bangs(e)?;
            } else if self.index_at(0) {
                let open = self.bump().span;
                self.brackets.push(('[', open));
                let key = self.with_ctx(Ctx::default(), |p| p.parse_expr())?;
                let close = self.expect_close(Tok::RBracket)?;
                let span = e.span.to(close);
                if let Some(k) = constant_position(&key) {
                    if k <= 0 && !self.dict_here(&e) {
                        return Err(self.bad_position(&e, k, span));
                    }
                }
                let args = vec![Arg { name: None, value: e }, Arg { name: None, value: key }];
                e = mk(ExprKind::Call { callee: Box::new(name_expr(INDEX_FN, open)), args }, span);
            } else {
                return Ok(e);
            }
            n += 1;
            self.chain_guard(n)?;
        }
    }

    /// Is `e` (or what it is an element of) a name the program binds to a dictionary written out? There 0 and negatives are keys.
    fn dict_here(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Name(n) => self.dict_names.contains(&crate::value::fold_name(&n.name)),
            ExprKind::Call { callee, args } if args.len() == 2 && matches!(&callee.kind, ExprKind::Name(f) if f.name == INDEX_FN) => self.dict_here(&args[0].value),
            _ => false,
        }
    }

    /// `س[0]` / `س[-1]` with the position written out: the decision on counting (counted from 1, nothing from the end).
    #[cold]
    #[inline(never)]
    fn bad_position(&mut self, object: &Expr, k: i64, whole: Span) -> Abort {
        let name = self.text_of(object.span).map(|t| t.trim().to_string()).filter(|t| !t.is_empty() && !t.contains('\n')).unwrap_or_else(|| "س".to_string());
        let len = concat!(w!(fn.len), " ");
        let (message, help, fix) = if k == 0 {
            (
                "الموقع 0 غير موجود: العد بنهج من 1.".to_string(),
                format!("العد بنهج من 1: الأول {name}[1]، والآخر {name}[{len}{name}]."),
                format!("{name}[1]"),
            )
        } else {
            let from_end = if k == -1 { format!("{name}[{len}{name}]") } else { format!("{name}[{len}{name} - {}]", -k - 1) };
            (
                format!("لا عدّ من الآخر بالسالب: الموقع {} غير صالح.", k),
                format!("للآخر اكتب {name}[{len}{name}]، وقبله بواحد {name}[{len}{name} - 1]. المواقع من 1 إلى عدد العناصر."),
                from_end,
            )
        };
        let mut d = Diagnostic::error("P048", whole, message).with_help(help);
        if let Some(line) = self.line_with(whole.start, whole.end, &fix) {
            d = d.with_suggestion(line);
        }
        self.error(d)
    }

    /// `[a، b]`: a list written out; commas (and nothing else) separate its items.
    #[inline(never)]
    fn parse_bracket_list(&mut self) -> PResult<Expr> {
        let open = self.bump().span;
        self.brackets.push(('[', open));
        let mut items = vec![];
        while !self.at(&Tok::RBracket) {
            items.push(self.with_ctx(Ctx { listed: true, ..Ctx::default() }, |p| p.parse_expr())?);
            self.chain_guard(items.len())?;
            if !self.at(&Tok::Comma) {
                break;
            }
            self.bump();
        }
        let close = self.expect_close(Tok::RBracket)?;
        Ok(mk(ExprKind::List(items), open.to(close)))
    }

    #[inline(never)]
    fn parse_bangs(&mut self, mut e: Expr) -> PResult<Expr> {
        while self.at(&Tok::Bang) {
            let sp = self.bump().span;
            let f = if self.bang_is_word { wn!(lib.math.factorial) } else { FACTORIAL_FN };
            e = call_expr(f, sp, vec![e]);
            self.chain_guard(1)?;
        }
        Ok(e)
    }

    fn parse_atom_inner(&mut self) -> PResult<Expr> {
        let t = self.peek().clone();
        let span = self.cur_span();
        match t {
            Tok::Int(n) => {
                self.bump();
                Ok(mk(ExprKind::Int(n), span))
            }
            Tok::BigInt(b) => {
                self.bump();
                Ok(mk(ExprKind::BigInt(b), span))
            }
            Tok::Float(f) => {
                self.bump();
                Ok(mk(ExprKind::Float(f), span))
            }
            Tok::Str(pieces) => {
                self.bump();
                self.parse_string(pieces, span)
            }
            Tok::Kw(Kw::True) => {
                self.bump();
                Ok(mk(ExprKind::Bool(true), span))
            }
            Tok::Kw(Kw::False) => {
                self.bump();
                Ok(mk(ExprKind::Bool(false), span))
            }
            Tok::Ident(name) => {
                if self.kw_at(1, Kw::Gives) {
                    return self.parse_lambda();
                }
                if self.kw_at(1, Kw::Has) {
                    return self.parse_constructor();
                }
                if self.fn_value_here() {
                    return self.parse_fn_value();
                }
                self.bump();
                Ok(mk(ExprKind::Name(Ident { name, span }), span))
            }
            Tok::LParen => {
                let open = self.bump().span;
                self.brackets.push(('(', open));
                let inner = self.with_ctx(Ctx::default(), |p| p.parse_expr())?;
                let close = self.expect_close(Tok::RParen)?;
                Ok(mk(inner.kind, open.to(close)))
            }
            Tok::LBracket => self.parse_bracket_list(),
            Tok::Kw(Kw::List) => self.parse_list_literal(),
            Tok::Kw(Kw::Dict) => self.parse_dict_literal(),
            Tok::Kw(k @ (Kw::Success | Kw::Fail)) => {
                self.bump();
                if !self.atom_start_at(0) && !self.at(&Tok::Minus) {
                    return Err(self.unexpected("قيمة بعد نجاح/فشل"));
                }
                let v = self.nested(|p| p.parse_signed(false))?;
                Ok(call_expr(kw_name(k), span, vec![v]))
            }
            Tok::Kw(Kw::Try) => {
                self.bump();
                if !self.atom_start_at(0) && !self.at(&Tok::Minus) {
                    return Err(self.unexpected(concat!("تعبير بعد «", w!(kw.try), "»")));
                }
                let v = self.nested(|p| p.parse_signed(true))?;
                let sp = span.to(v.span);
                Ok(mk(ExprKind::Try(Box::new(v)), sp))
            }
            Tok::Kw(Kw::No) if self.ident_is(1, wn!(ctx.nothing)) => {
                let sp = self.bump_n(2);
                Ok(name_expr(NONE_NAME, sp))
            }
            Tok::Kw(k @ (Kw::Await | Kw::Unsafe)) => Err(self.reserved_as_name(k)),
            Tok::Newline | Tok::Eof | Tok::Dedent | Tok::Indent if !self.brackets.is_empty() => Err(self.open_bracket_err()),
            _ => Err(self.unexpected("قيمة أو تعبير")),
        }
    }

    // `س يعطي تعبير`
    fn parse_lambda(&mut self) -> PResult<Expr> {
        let param = self.expect_ident("اسم معامل الدالة القصيرة")?;
        self.bump(); // يعطي
        let body = self.parse_expr()?;
        let span = param.span.to(body.span);
        Ok(mk(ExprKind::Lambda { params: vec![param], body: Box::new(body) }, span))
    }

    // `طالب له اسم "x" و علامة 3`
    fn parse_constructor(&mut self) -> PResult<Expr> {
        let name = self.expect_ident("اسم النوع")?;
        self.bump(); // له
        let mut args = vec![];
        let mut end = name.span;
        loop {
            let field = self.expect_ident("اسم حقل")?;
            if !self.atom_start_at(0) {
                return Err(self.unexpected(&format!("قيمة للحقل «{}»", field.name)));
            }
            let v = self.parse_item()?;
            end = end.to(v.span);
            args.push(Arg { name: Some(field), value: v });
            self.chain_guard(args.len())?;
            // `و` + (name له ...) starts a new list item, not another field; so does a lone variant name (a field is a name
            // followed by its value): `دائرة لها نق 1 و نقطة`
            let next_is_item = matches!(self.peek_at(1), Tok::Ident(_)) && (self.kw_at(2, Kw::Has) || self.lone_variant_at(1));
            if self.at_item_sep() && !next_is_item {
                self.bump();
                continue;
            }
            break;
        }
        let span = name.span.to(end);
        Ok(mk(ExprKind::Call { callee: Box::new(name_expr(&name.name, name.span)), args }, span))
    }

    /// Is the token `n` ahead the name of a declared variant with no value after it?
    fn lone_variant_at(&self, n: usize) -> bool {
        match self.peek_at(n) {
            Tok::Ident(w) => !self.atom_start_at(n + 1) && !matches!(self.peek_at(n + 1), Tok::Minus) && self.names.variants.contains(&crate::value::fold_name(w)),
            _ => false,
        }
    }

    /// `و`-separated items on one line (cursor on the first item).
    fn parse_item_line(&mut self, out: &mut Vec<Expr>) -> PResult<()> {
        loop {
            out.push(self.parse_item()?);
            self.chain_guard(out.len())?;
            if self.at_item_sep() {
                self.bump();
                continue;
            }
            return Ok(());
        }
    }

    /// Vertical form: `NEWLINE INDENT line* DEDENT`; cursor on the Newline.
    fn parse_vertical<T>(
        &mut self,
        what: &str,
        mut line: impl FnMut(&mut Self, &mut Vec<T>) -> PResult<()>,
    ) -> PResult<Vec<T>> {
        self.bump(); // Newline
        if !self.at(&Tok::Indent) {
            return Err(self.unexpected(&format!("سطور {what} مزاحة تحت الكلمة")));
        }
        self.bump();
        let mut out = vec![];
        loop {
            match self.peek() {
                Tok::Eof => break,
                Tok::Dedent => {
                    self.bump();
                    break;
                }
                Tok::Newline => {
                    self.bump();
                    continue;
                }
                Tok::Indent => return Err(self.unexpected("سطر بنفس مسافة باقي السطور")),
                _ => {}
            }
            line(self, &mut out)?;
            if !matches!(self.peek(), Tok::Newline | Tok::Dedent | Tok::Eof) {
                return Err(self.unexpected(concat!("«", w!(kw.and), "» أو نهاية السطر")));
            }
        }
        self.block_end_pos = Some(self.pos);
        Ok(out)
    }

    /// Nothing follows the word `قائمة` / `قاموس` that could be an item: the end of the statement, a closing bracket, a
    /// separator (`،` or `و`) or a preposition (`أضف قائمة إلى ق`). Alone, the word is the empty collection.
    fn bare_collection_here(&self) -> bool {
        self.at_end_of_stmt()
            || self.at_item_sep()
            || matches!(self.peek(), Tok::RParen | Tok::RBracket | Tok::RBrace)
            || matches!(self.peek(), Tok::Kw(k) if is_prep(*k))
    }

    // `قائمة a و b` / `قائمة فارغة` / `قائمة` alone (empty) / vertical
    fn parse_list_literal(&mut self) -> PResult<Expr> {
        let start = self.bump().span;
        let items = if self.ident_is(0, wn!(ctx.empty)) || self.ident_is(0, wa!(ctx.empty)) {
            self.bump();
            vec![]
        } else if self.at(&Tok::Newline) && self.peek_at(1) == &Tok::Indent {
            self.with_ctx(Ctx { item: true, ..Ctx::default() }, |p| {
                p.parse_vertical("القائمة", |p, out| p.parse_item_line(out))
            })?
        } else if self.bare_collection_here() {
            // the formatter writes the full form
            self.edits.push((start, concat!(w!(kw.list), " ", w!(ctx.empty)).to_string()));
            vec![]
        } else {
            let mut v = vec![];
            self.parse_item_line(&mut v)?;
            v
        };
        let span = self.finish(start);
        Ok(mk(ExprKind::List(items), span))
    }

    // `قاموس k هو v و ...` / `قاموس فارغ` / `قاموس` alone (empty) / vertical
    fn parse_dict_literal(&mut self) -> PResult<Expr> {
        let start = self.bump().span;
        let items = if self.ident_is(0, wa!(ctx.empty)) || self.ident_is(0, wn!(ctx.empty)) {
            self.bump();
            vec![]
        } else if self.at(&Tok::Newline) && self.peek_at(1) == &Tok::Indent {
            self.with_ctx(Ctx { item: true, ..Ctx::default() }, |p| {
                p.parse_vertical("القاموس", |p, out| p.parse_pair_line(out))
            })?
        } else if self.bare_collection_here() {
            self.edits.push((start, concat!(w!(kw.dict), " ", wa!(ctx.empty)).to_string()));
            vec![]
        } else {
            let mut v = vec![];
            self.parse_pair_line(&mut v)?;
            v
        };
        let span = self.finish(start);
        Ok(mk(ExprKind::Dict(items), span))
    }

    fn parse_pair_line(&mut self, out: &mut Vec<(Expr, Expr)>) -> PResult<()> {
        loop {
            let k = self.parse_item()?;
            if !self.ident_is(0, wn!(ctx.is)) {
                return Err(self.unexpected(concat!("كلمة «", w!(ctx.is), "» بين المفتاح وقيمته")));
            }
            self.bump();
            let v = self.parse_item()?;
            out.push((k, v));
            self.chain_guard(out.len())?;
            if self.at_item_sep() {
                self.bump();
                continue;
            }
            return Ok(());
        }
    }

    // ----- strings ----------------------------------------------------------------

    fn parse_string(&mut self, pieces: Vec<StrPiece>, span: Span) -> PResult<Expr> {
        let mut parts = Vec::with_capacity(pieces.len());
        for piece in pieces {
            match piece {
                StrPiece::Text(s) => parts.push(StrPart::Text(s)),
                StrPiece::Code(code, off) => {
                    if code.trim().is_empty() {
                        return Err(self.empty_interpolation(off, code.len()));
                    }
                    let mut toks = match lexer::lex_expr(&code, self.file, off) {
                        Ok(t) => t,
                        Err(ds) => {
                            self.errors.extend(ds);
                            return Err(Abort);
                        }
                    };
                    super::math_words::read_numbers(&mut toks, &self.math.own, &mut self.errors);
                    super::apply_aliases(&mut toks, &self.aliases);
                    super::fold::apply(&mut toks, &self.canon);
                    let mut sub = Parser::new(toks, self.file, self.src);
                    sub.canon = self.canon.clone();
                    sub.aliases = self.aliases.clone();
                    sub.bang_is_word = self.bang_is_word;
                    sub.live = self.live;
                    sub.fns = self.fns.clone();
                    sub.article_defs = self.article_defs.clone();
                    sub.open_names = self.open_names.clone();
                    sub.shadowed = self.shadowed.clone();
                    sub.names = self.names.clone();
                    sub.upgrade = self.upgrade.as_ref().filter(|_| super::upgrade::DETECT).map(|_| Default::default());
                    sub.pipe_off = self.pipe_off;
                    sub.math = self.math.clone();
                    let mut result = sub.parse_expr();
                    self.edits.append(&mut sub.edits);
                    if result.is_ok() && !sub.at(&Tok::Eof) {
                        let _ = sub.unexpected("نهاية التعبير");
                        result = Err(Abort);
                    }
                    self.errors.append(&mut sub.errors);
                    if let (Some(all), Some(part)) = (&mut self.upgrade, sub.upgrade) {
                        all.found.extend(part.found);
                    }
                    match result {
                        Ok(e) => parts.push(StrPart::Expr(e)),
                        Err(Abort) => return Err(Abort),
                    }
                }
            }
        }
        Ok(mk(ExprKind::Str(parts), span))
    }

    #[cold]
    #[inline(never)]
    fn empty_interpolation(&mut self, off: u32, len: usize) -> Abort {
        let sp = Span::new(self.file, (off as usize).saturating_sub(1), off as usize + len + 1);
        self.error(
            Diagnostic::error("P012", sp, "الأقواس {} داخل النص فارغة.")
                .with_help("اكتب داخل {} اسم متغير أو تعبيرًا تريد طباعته مثل {الاسم}. لكتابة القوسين نفسيهما اكتب {{ و }}.")
                .with_suggestion("\"مرحبا {الاسم}\""),
        )
    }

    // ----- patterns -----------------------------------------------------------------

    /// literal | `VARIANT` | `VARIANT NAME` | `نجاح NAME` | `فشل NAME` | `بعض NAME` | `لا شيء` | `_`
    pub(super) fn parse_pattern(&mut self) -> PResult<Pattern> {
        self.nested(|p| p.parse_pattern_inner())
    }

    fn parse_pattern_inner(&mut self) -> PResult<Pattern> {
        let t = self.peek().clone();
        let span = self.cur_span();
        match t {
            Tok::Int(n) => {
                self.bump();
                Ok(Pattern::Int(n, span))
            }
            Tok::BigInt(b) => {
                self.bump();
                Ok(Pattern::BigInt(b, span))
            }
            Tok::Float(f) => {
                self.bump();
                Ok(Pattern::Float(f, span))
            }
            Tok::Minus => {
                self.bump();
                match self.peek().clone() {
                    Tok::Int(n) => {
                        let sp = span.to(self.bump().span);
                        Ok(Pattern::Int(n.wrapping_neg(), sp))
                    }
                    Tok::BigInt(b) => {
                        let sp = span.to(self.bump().span);
                        if &*b == "9223372036854775808" {
                            Ok(Pattern::Int(i64::MIN, sp))
                        } else {
                            Ok(Pattern::BigInt(std::sync::Arc::from(format!("-{b}")), sp))
                        }
                    }
                    Tok::Float(f) => {
                        let sp = span.to(self.bump().span);
                        Ok(Pattern::Float(-f, sp))
                    }
                    _ => Err(self.unexpected("رقم بعد علامة «-» بالنمط")),
                }
            }
            Tok::Str(pieces) => {
                self.bump();
                let s = self.plain_string(&pieces, span, "النص في النمط")?;
                Ok(Pattern::Str(s, span))
            }
            Tok::Kw(Kw::True) => {
                self.bump();
                Ok(Pattern::Bool(true, span))
            }
            Tok::Kw(Kw::False) => {
                self.bump();
                Ok(Pattern::Bool(false, span))
            }
            Tok::Kw(Kw::No) if self.ident_is(1, wn!(ctx.nothing)) => {
                let sp = self.bump_n(2);
                Ok(Pattern::Name(ident_at(NONE_NAME, sp)))
            }
            Tok::Kw(k @ (Kw::Success | Kw::Fail)) => {
                self.bump();
                let head = ident_at(kw_name(k), span);
                let arg = self.parse_pattern_arg()?;
                Ok(Pattern::Ctor { path: vec![head], args: vec![arg], span: self.finish(span) })
            }
            Tok::Ident(name) => {
                self.bump();
                if name == "_" {
                    return Ok(Pattern::Wildcard(span));
                }
                let head = Ident { name, span };
                if matches!(self.peek(), Tok::Ident(_)) {
                    let arg = self.parse_pattern_arg()?;
                    return Ok(Pattern::Ctor { path: vec![head], args: vec![arg], span: self.finish(span) });
                }
                Ok(Pattern::Name(head))
            }
            Tok::Kw(k) => Err(self.reserved_as_name(k)),
            _ => Err(self.unexpected(concat!("نمط (رقم أو نص أو اسم حالة أو ", w!(kw.no), " ", w!(ctx.nothing), ")"))),
        }
    }

    /// The single payload binder of `VARIANT NAME`.
    fn parse_pattern_arg(&mut self) -> PResult<Pattern> {
        match self.peek().clone() {
            Tok::Ident(n) if n == "_" => {
                let sp = self.bump().span;
                Ok(Pattern::Wildcard(sp))
            }
            Tok::Ident(n) => {
                let sp = self.bump().span;
                Ok(Pattern::Name(Ident { name: n, span: sp }))
            }
            _ => Err(self.unexpected("اسم للقيمة داخل الحالة")),
        }
    }
}

/// Does a `عرّف` of the file write the slots of `name` (folded) in an order? (a built-in has no such order)
fn preps_known_order(names: &super::binding::Names, folded: &str) -> bool {
    names.user_order.iter().any(|(n, o)| n == folded && !o.is_empty())
}

/// The position of an element written as a number (`0`, `3`, `-2`).
fn constant_position(key: &Expr) -> Option<i64> {
    match &key.kind {
        ExprKind::Int(n) => Some(*n),
        ExprKind::Unary { op: UnaryOp::Neg, expr } => match &expr.kind {
            ExprKind::Int(n) => Some(-*n),
            _ => None,
        },
        _ => None,
    }
}

/// A comparison; `ع ليس ضمن ق` (membership written with two words) is the negation of the membership. Apart so the frame of
/// `parse_cmp` (on the recursion of a deep program) stays small.
#[inline(never)]
fn mk_cmp(op: BinOp, words: usize, left: Expr, right: Expr) -> Expr {
    let e = mk_bin(op, left, right);
    if op != BinOp::In || words != 2 {
        return e;
    }
    let span = e.span;
    mk(ExprKind::Unary { op: UnaryOp::Not, expr: Box::new(e) }, span)
}
