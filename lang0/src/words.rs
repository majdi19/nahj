//! The words of the language, generated at build time from `كلمات.txt` (the only place a word is written):
//! - `w!(kw.let)` the word as shown, `wn!(...)` normalized, and the patterns `wp!(...)` / `wpf!(...)` with every accepted
//!   spelling (normalized / folded). All of them expand to string literals, so they work in `match`, `concat!` and `static`s;
//! - the keyword tables that `config` re-exports, `GLOBAL_NAMES` and `BUILTIN_ALIASES`.

use crate::config::Kw;

include!(concat!(env!("OUT_DIR"), "/words.rs"));

/// One row of the table.
#[cfg(feature = "words")]
pub struct Row {
    pub id: &'static str,
    pub word: &'static str,
    /// Accepted and old spellings: the formatter rewrites them to `word`.
    pub synonyms: &'static [&'static str],
    /// Agreement forms: the formatter keeps them.
    pub forms: &'static [&'static str],
    pub line_start: &'static [(&'static str, &'static str)],
    /// The prose style's words (`~` soft, `+` phrase), see `كلمات.txt`.
    pub prose: &'static [&'static str],
}

/// The word of the table for a built-in name written in another accepted spelling; any other name as it is (also a spelling
/// that another built-in has as its word: `اقرأ` of Arduino when only the files' one is renamed).
pub fn canon(name: &str) -> &str {
    if BUILTIN_ALIASES.is_empty() {
        return name;
    }
    BUILTIN_ALIASES.iter().find(|(a, _, own)| *own && *a == name).map_or(name, |(_, w, _)| *w)
}
