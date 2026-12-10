//! Tokens produced by the lexer (CONTRACT between lexer and parser).

use crate::config::Kw;
use crate::span::Span;

#[derive(Clone, Debug, PartialEq)]
pub enum StrPiece {
    /// Literal text, escapes already processed (`{{` -> `{`).
    Text(String),
    /// Source text of an interpolated expression `{...}` and the absolute
    /// byte offset where it starts (parser re-lexes it with `lexer::lex_expr`).
    Code(String, u32),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    /// Normalized identifier (no harakat/tatweel, Arabic digits -> ASCII, ی/ک/ى folded).
    Ident(String),
    Kw(Kw),
    Int(i64),
    /// An integer literal that does not fit in an `i64` (`Int` is frozen, so the big ones get their own token).
    /// The decimal digits (no sign, no leading zeros): the front end never needs the number itself, only the text.
    BigInt(std::sync::Arc<str>),
    Float(f64),
    Str(Vec<StrPiece>),

    // Brackets
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,

    // Punctuation
    Comma,    // , or ،
    Colon,    // :
    Dot,      // .
    Question, // ؟ or ?  (postfix error propagation)
    Bang,     // !  glued after a value: the factorial (`5!`, `ن!`, `(ن - 1)!`); `!=` is always NotEq

    // Operators
    Assign,      // =
    PlusAssign,  // +=
    MinusAssign, // -=
    StarAssign,  // *=
    SlashAssign, // /=
    PercentAssign, // %=
    Plus,        // +
    Minus,       // -
    Star,        // * or ×
    Slash,       // / or ÷
    SlashSlash,  // //
    Percent,     // %
    Caret,       // ^  (power)
    EqEq,        // ==
    NotEq,       // !=
    Lt,          // <
    LtEq,        // <=
    Gt,          // >
    GtEq,        // >=

    // Layout
    /// End of a logical line (also produced by `;` and `؛`).
    Newline,
    Indent,
    Dedent,
    Eof,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
}
