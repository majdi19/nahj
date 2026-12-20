//! The binding rule of prepositions (نهج 0.2): the value of a preposition is an atom or an application (it does not reach
//! into the arithmetic around it), and an inner application takes a preposition itself when that preposition is one of its
//! slots and is still empty (`من` followed by an imported module goes to it as well). An unknown head takes none, a comma
//! never sticks to an inner head, and the head of the sentence collects all the others. نهج بنهج follows the same rule
//! (`نهج-بنهج/مفسر.nahj`).
//!
//! The prepositions are the delimiters of the arguments, and arithmetic and comparison bind tighter than they do. An
//! argument (the first one, or one after a preposition) that is followed by an operator and then by a preposition **its own
//! head takes** reads as a whole expression of the comparison level (not `ليس`, `و`, `أو`): `أضف س * 10 إلى ق`,
//! `ضع ك + 3 في صندوق عند "ماء"` (`widen` in `expr.rs`). The last argument of a head that is a whole expression statement
//! reaches to the end of the statement: `ضع 0 في ق عند ي + 1`, but only when that head is a command (`is_command`: a built-in
//! that changes something, or a `عدّل` function). Anywhere else the last argument stays an atom or an application:
//! `قيمة "أ" من د + 1` is `(قيمة "أ" من د) + 1`, also as a statement.

use super::*;

/// A set of prepositions: one bit per keyword.
pub(crate) const fn bit(k: Kw) -> u64 {
    1 << k as u32
}

/// What the rule needs from the whole file (collected by `known_functions`).
#[derive(Default)]
pub(super) struct Names {
    /// `عرّف` / `عدّل` names (folded) with the prepositions of their headers.
    pub(super) user: Vec<(String, u64)>,
    /// The same prepositions in the order the header writes them (`ثلاثي(1، 2، 3)` fills them one by one).
    pub(super) user_order: Vec<(String, Vec<Kw>)>,
    /// The names of the imported modules.
    pub(super) modules: Vec<String>,
    /// The names of the variants declared by `نوع ... إما` (folded): a lone one after `و` in a list starts a new item.
    pub(super) variants: Vec<String>,
    /// The `عدّل` functions (folded): commands, which change something and give nothing worth using back.
    pub(super) commands: Vec<String>,
}

impl<'s> Parser<'s> {
    /// Is the folded name written at the token `i` a variable or a parameter there (so not the function of that name)?
    pub(super) fn hidden(&self, folded: &str, i: usize) -> bool {
        let at = self.toks[i].span.start;
        self.shadowed.iter().any(|(n, from, to)| n == folded && *from <= at && at <= *to)
    }

    /// Is `name`, written at the token `i`, a name with the article that is called all the same: a function this file defines
    /// (unless a variable or a parameter there has the name), or a name an imported file may define (the file does not bind it)?
    pub(super) fn article_fn(&self, name: &str, i: usize) -> bool {
        let folded = crate::value::fold_name(name);
        if self.names.user.iter().any(|(n, _)| *n == folded) {
            return !self.hidden(&folded, i);
        }
        self.open_names.as_ref().is_some_and(|b| !nahw::owns(b, name))
    }

    /// The prepositions of the function `name` written at the token `i`. `None`: not a function the parser knows.
    pub(super) fn slots_of(&self, name: &str, i: usize) -> Option<u64> {
        let folded = crate::value::fold_name(name);
        let mut user = None;
        for (n, slots) in &self.names.user {
            if *n == folded {
                user = Some(user.unwrap_or(0) | slots);
            }
        }
        // `hidden` walks every binding of the file: only for a name that is a function at all
        let slots = user.or_else(|| Some(crate::stdlib::prep_slots(name)).filter(|s| *s != 0))?;
        (!self.hidden(&folded, i)).then_some(slots)
    }

    /// Is `name` a command: a built-in that changes something and gives nothing worth using (`ضع`, `أضف`, `احذف`...), or a
    /// `عدّل` function of the file? Only the last argument of a command reaches to the end of its statement; a value function
    /// (`قيمة م من ق * 2`) keeps the arithmetic outside it.
    pub(super) fn is_command(&self, name: &str) -> bool {
        let folded = crate::value::fold_name(name);
        self.names.commands.contains(&folded)
            || matches!(
                folded.as_str(),
                wpf!(fn.put) | wpf!(fn.append) | wpf!(fn.remove) | wpf!(fn.sort) | wpf!(fn.reverse)
                    | wpf!(ctx.add_to) | wpf!(ctx.sub_from)
                    | wpf!(lib.files.write) | wpf!(lib.files.append) | wpf!(lib.files.write_bytes)
                    | wpf!(lib.db.put) | wpf!(lib.db.delete) | wpf!(lib.db.insert) | wpf!(lib.db.remove_rows)
                    | wpf!(lib.term.move) | wpf!(lib.term.color) | wpf!(lib.term.write)
                    | wpf!(lib.danger.write) | wpf!(lib.arduino.set) | wpf!(lib.arduino.on) | wpf!(lib.arduino.off)
            )
    }

    /// Is the preposition `k`, `n` tokens after the cursor, followed by the name of an imported module?
    pub(super) fn module_from(&self, k: Kw, n: usize) -> bool {
        k == Kw::From && matches!(self.peek_at(n + 1), Tok::Ident(m) if self.names.modules.contains(m))
    }

    /// Does an inner application of `name` (written at the token `i`, with the arguments `args` so far) take the
    /// preposition `k`, found `n` tokens after the cursor?
    #[inline(never)]
    pub(super) fn inner_takes(&self, name: &str, i: usize, args: &[Arg], k: Kw, n: usize) -> bool {
        let prep = kw_name(k);
        let filled = args.iter().any(|a| a.name.as_ref().map_or(false, |x| x.name == prep));
        // `استدع من بايثون` repeats `مع`
        if (has_article(name) && !self.article_fn(name, i)) || filled && !(k == Kw::With && name == wn!(lib.python.call)) {
            return false;
        }
        let slots = self.slots_of(name, i).unwrap_or(0);
        slots & bit(k) != 0 || self.module_from(k, n) && (!args.is_empty() || slots != 0)
    }

    /// Is there a preposition on the rest of the line, outside every bracket? (the cheap test before a closed argument is tried)
    pub(super) fn prep_ahead(&self) -> bool {
        let mut depth = 0i32;
        for t in &self.toks[self.pos..] {
            match &t.tok {
                Tok::LParen | Tok::LBracket | Tok::LBrace => depth += 1,
                Tok::RParen | Tok::RBracket | Tok::RBrace => {
                    depth -= 1;
                    if depth < 0 {
                        return false;
                    }
                }
                Tok::Newline | Tok::Eof | Tok::Dedent | Tok::Indent if depth == 0 => return false,
                Tok::Kw(k) if depth == 0 && is_prep(*k) => return true,
                _ => {}
            }
        }
        false
    }

    /// May the head `name` (written at the token `i`) end its argument at the preposition `k` at the cursor? `args` are the
    /// arguments before the closed one, and `own` is the preposition of the closed one (`None` for the first). The head of
    /// the sentence takes the prepositions of its own slots; an inner head takes the ones that are still empty; an unknown
    /// head takes none (except `من` before an imported module, as everywhere).
    #[inline(never)]
    pub(super) fn closes(&self, name: &str, i: usize, args: &[Arg], own: Option<&str>, k: Kw, outer: bool) -> bool {
        let slots = self.slots_of(name, i);
        if outer {
            return slots.map_or(false, |s| s & bit(k) != 0) || self.module_from(k, 0);
        }
        let prep = kw_name(k);
        let filled = own == Some(prep) || args.iter().any(|a| a.name.as_ref().map_or(false, |x| x.name == prep));
        if (has_article(name) && !self.article_fn(name, i)) || filled && !(k == Kw::With && name == wn!(lib.python.call)) {
            return false;
        }
        slots.unwrap_or(0) & bit(k) != 0 || self.module_from(k, 0)
    }
}
