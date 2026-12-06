//! Several names in one line (قرارات/عدة-تعريفات.md):
//!   - `ليكن أ = 1 و ب = 2`  several definitions;
//!   - `ليكن أ و ب = 0`      one value for all of them, computed once;
//!   - `أ و ب = 0`           the same without the word: a list of targets (`أ و ب == 0` stays the logical «و»).
//! All of them become ordinary statements here (`ب = أ` after the first), so no engine knows the forms.
//!
//! Inside the value of a `ليكن`, «و» then a name then a single `=` starts the next definition, outside parentheses and outside
//! the condition of `قيمة إذا شرط وإلا قيمة`. The name there must be new: `=` written for `==` must not pass silently (P044).
//! The statement of such a definition starts at its NAME (every other `Bind` starts at its word): `implicit.rs` reads that.

use super::*;

/// Is token `at` the first of `NAME (و NAME)+ =`?
pub(super) fn is_target_list(toks: &[Token], at: usize) -> bool {
    let tok = |i: usize| toks.get(i).map(|t| &t.tok);
    if !matches!(tok(at), Some(Tok::Ident(_))) {
        return false;
    }
    let mut i = at + 1;
    while matches!(tok(i), Some(Tok::Kw(Kw::And))) && matches!(tok(i + 1), Some(Tok::Ident(_))) {
        i += 2;
    }
    i > at + 1 && matches!(tok(i), Some(Tok::Assign))
}

/// Is the `و` at token `and` one that joins the names of a target list (at the start of a statement, or after `ليكن`)?
/// For the passes that collect the names a program binds: the name before it is bound.
pub(crate) fn in_target_list(toks: &[Token], and: usize) -> bool {
    let tok = |i: usize| toks.get(i).map(|t| &t.tok);
    if !matches!(tok(and), Some(Tok::Kw(Kw::And))) || and == 0 || !matches!(tok(and - 1), Some(Tok::Ident(_))) {
        return false;
    }
    let mut first = and - 1;
    while first >= 2 && matches!(tok(first - 1), Some(Tok::Kw(Kw::And))) && matches!(tok(first - 2), Some(Tok::Ident(_))) {
        first -= 2;
    }
    let starts = first == 0 || matches!(tok(first - 1), Some(Tok::Newline | Tok::Indent | Tok::Dedent | Tok::Kw(Kw::Let | Kw::Else)));
    starts && is_target_list(toks, first)
}

impl<'s> Parser<'s> {
    /// The token of the `و` that starts the next definition of this line, if there is one.
    fn next_definition_at(&self) -> Option<usize> {
        let (mut parens, mut conditions) = (0usize, 0usize);
        for i in self.pos..self.toks.len() {
            match self.toks[i].tok {
                Tok::LParen | Tok::LBracket | Tok::LBrace => parens += 1,
                Tok::RParen | Tok::RBracket | Tok::RBrace => parens = parens.saturating_sub(1),
                Tok::Newline | Tok::Indent | Tok::Dedent if parens == 0 => return None,
                Tok::Eof => return None,
                Tok::Kw(Kw::If) => conditions += 1,
                Tok::Kw(Kw::Else) => conditions = conditions.saturating_sub(1),
                Tok::Kw(Kw::And) if parens == 0 && conditions == 0 => {
                    if matches!(self.toks.get(i + 1).map(|t| &t.tok), Some(Tok::Ident(_)))
                        && matches!(self.toks.get(i + 2).map(|t| &t.tok), Some(Tok::Assign))
                    {
                        return Some(i);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// The value of a `ليكن`: it ends before the next definition of the line.
    pub(super) fn parse_let_value(&mut self) -> PResult<Expr> {
        let Some(stop) = self.next_definition_at() else { return self.parse_expr() };
        // the expression sees the end of a line there
        let and = std::mem::replace(&mut self.toks[stop].tok, Tok::Newline);
        let value = self.parse_expr();
        let short = self.pos < stop;
        self.toks[stop].tok = and;
        let value = value?;
        if short {
            return Err(self.unexpected("نهاية السطر"));
        }
        Ok(value)
    }

    /// `... و ب = y و ج = z` after the first definition (or after the shared form).
    pub(super) fn parse_more_lets(&mut self, first: Stmt, mut names: Vec<String>) -> PResult<Stmt> {
        let mut more = vec![];
        while self.at_kw(Kw::And) && matches!(self.peek_at(1), Tok::Ident(_)) && matches!(self.peek_at(2), Tok::Assign) {
            self.bump();
            let name = self.expect_ident("اسم المتغير")?;
            self.new_in_line(&mut names, &name)?;
            self.bump();
            let value = self.parse_let_value()?;
            more.push(Stmt { span: name.span.to(value.span), kind: StmtKind::Bind { mutable: true, name, ty: None, value } });
        }
        self.pending.append(&mut more);
        Ok(first)
    }

    fn new_in_line(&mut self, names: &mut Vec<String>, name: &Ident) -> PResult<()> {
        if names.contains(&name.name) {
            let d = Diagnostic::error("P044", name.span, format!("الاسم «{}» مكرر في السطر نفسه.", name.name))
                .with_help("اكتب كل اسم مرة واحدة. وإذا قصدت المقارنة فاكتب «==».");
            return Err(self.error(d));
        }
        names.push(name.name.clone());
        Ok(())
    }

    /// `NAME (و NAME)*` from the cursor, after the first name.
    fn rest_of_names(&mut self, first: Ident) -> PResult<Vec<Ident>> {
        let mut names = vec![first.name.clone()];
        let mut ids = vec![first];
        while self.at_kw(Kw::And) {
            self.bump();
            let name = self.expect_ident("اسم المتغير")?;
            self.new_in_line(&mut names, &name)?;
            ids.push(name);
            self.chain_guard(ids.len())?;
        }
        Ok(ids)
    }

    /// `ليكن أ و ب = e`
    #[inline(never)]
    pub(super) fn parse_shared(&mut self, start: Span, first: Ident) -> PResult<Stmt> {
        let ids = self.rest_of_names(first)?;
        let word = format!("{} ", w!(kw.let));
        if self.at(&Tok::EqEq) {
            return Err(self.eq_for_assign(w!(kw.let), &ids[0]));
        }
        if !self.at(&Tok::Assign) {
            return Err(self.names_without_value(&word, &ids));
        }
        self.bump();
        let value = self.parse_let_value()?;
        if self.at(&Tok::Comma) {
            return Err(self.several_values(&word, &ids));
        }
        let span = self.finish(start);
        let names: Vec<String> = ids.iter().map(|n| n.name.clone()).collect();
        let mut ids = ids.into_iter();
        let one = ids.next().expect("the first name");
        let source = Expr { kind: ExprKind::Name(one.clone()), span: one.span };
        for name in ids {
            self.pending.push(Stmt { span, kind: StmtKind::Bind { mutable: true, name, ty: None, value: source.clone() } });
        }
        let first = Stmt { span, kind: StmtKind::Bind { mutable: true, name: one, ty: None, value } };
        self.parse_more_lets(first, names)
    }

    /// `أ و ب = e` (`is_target_list` saw it): each name is assigned as `أ = e` would be, `e` runs once.
    #[inline(never)]
    pub(super) fn parse_target_list(&mut self) -> PResult<Stmt> {
        let first = self.expect_ident("اسم المتغير")?;
        let ids = self.rest_of_names(first)?;
        self.bump();
        let value = self.parse_expr()?;
        if self.at(&Tok::Comma) {
            return Err(self.several_values("", &ids));
        }
        let mut ids = ids.into_iter();
        let one = ids.next().expect("the first name");
        let source = Expr { kind: ExprKind::Name(one.clone()), span: one.span };
        for name in ids {
            let target = Expr { kind: ExprKind::Name(name.clone()), span: name.span };
            self.pending.push(Stmt { span: name.span, kind: StmtKind::Assign { target, op: AssignOp::Set, value: source.clone() } });
        }
        let span = one.span.to(value.span);
        let target = Expr { kind: ExprKind::Name(one), span: source.span };
        Ok(Stmt { span, kind: StmtKind::Assign { target, op: AssignOp::Set, value } })
    }

    #[cold]
    #[inline(never)]
    fn names_without_value(&mut self, word: &str, ids: &[Ident]) -> Abort {
        let sp = if self.at_end_of_stmt() { self.last } else { self.cur_span() };
        let list: Vec<&str> = ids.iter().map(|n| n.name.as_str()).collect();
        let joined = list.join(concat!(" ", w!(kw.and), " "));
        let each: Vec<String> = list.iter().enumerate().map(|(i, n)| format!("{n} = {}", i + 1)).collect();
        let each = each.join(concat!(" ", w!(kw.and), " "));
        let d = Diagnostic::error("P042", sp, format!("ينقص «=» والقيمة بعد «{word}{joined}»."))
            .with_help(format!("لكل اسم قيمته: «{word}{each}»، أو قيمة واحدة للجميع: «{word}{joined} = 0»."))
            .with_suggestion(format!("{word}{joined} = 0"));
        self.error(d)
    }

    #[cold]
    #[inline(never)]
    fn several_values(&mut self, word: &str, ids: &[Ident]) -> Abort {
        let sp = self.cur_span();
        let list: Vec<&str> = ids.iter().map(|n| n.name.as_str()).collect();
        let joined = list.join(concat!(" ", w!(kw.and), " "));
        let each: Vec<String> = list.iter().enumerate().map(|(i, n)| format!("{n} = {}", i + 1)).collect();
        let each = if word.is_empty() { format!("أو كل اسم في سطر: «{}»", each.join("» ثم «")) } else { format!("أو لكل اسم قيمته: «{word}{}»", each.join(concat!(" ", w!(kw.and), " "))) };
        let d = Diagnostic::error("P043", sp, "لا تقبل هذه الصيغة أكثر من قيمة بعد «=».")
            .with_help(format!("قيمة واحدة للجميع: «{word}{joined} = 0»، {each}."));
        self.error(d)
    }
}
