//! Ready fixes: pieces of source text that the first line of an error can quote, so that it says what to write with the writer's
//! own names (`اكتب: عنصر 3 من ق`). Plain functions over text; the errors of `errors.rs` use them.

fn digit_value(c: char) -> Option<u64> {
    match c {
        '0'..='9' => Some(c as u64 - '0' as u64),
        '٠'..='٩' => Some(c as u64 - '٠' as u64),
        '۰'..='۹' => Some(c as u64 - '۰' as u64),
        _ => None,
    }
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `text` with the first whole number whose value is `from` (outside a text in quotes, and not part of a word) written as `to`.
pub(super) fn replace_number(text: &str, from: u64, to: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut quoted = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            quoted = !quoted;
        } else if !quoted && digit_value(c).is_some() && (i == 0 || !word_char(chars[i - 1])) {
            let mut j = i;
            let mut value = Some(0u64);
            while j < chars.len() && digit_value(chars[j]).is_some() {
                value = value.and_then(|v| v.checked_mul(10)).and_then(|v| v.checked_add(digit_value(chars[j]).unwrap_or(0)));
                j += 1;
            }
            if value == Some(from) && (j == chars.len() || (!word_char(chars[j]) && chars[j] != '.')) {
                let mut out: String = chars[..i].iter().collect();
                out.push_str(to);
                out.extend(chars[j..].iter());
                return Some(out);
            }
            i = j;
            continue;
        }
        i += 1;
    }
    None
}

/// The byte offset of the LAST occurrence of one of `ops` outside brackets and texts, and the operator found (the longest one
/// that starts there). Word operators must be written with a space on both sides in `ops`.
pub(super) fn last_top_level<'a>(text: &str, ops: &[&'a str]) -> Option<(usize, &'a str)> {
    let mut depth = 0i32;
    let mut quoted = false;
    let mut found = None;
    let mut skip_to = 0usize;
    for (at, c) in text.char_indices() {
        if at < skip_to {
            continue;
        }
        match c {
            '"' => quoted = !quoted,
            '(' | '[' | '{' if !quoted => depth += 1,
            ')' | ']' | '}' if !quoted => depth -= 1,
            _ if !quoted && depth == 0 => {
                if let Some(op) = ops.iter().filter(|op| text[at..].starts_with(**op)).max_by_key(|op| op.len()) {
                    found = Some((at, *op));
                    skip_to = at + op.len();
                }
            }
            _ => {}
        }
    }
    found
}

/// Are the brackets of `text` balanced (texts in quotes left out)?
pub(super) fn balanced(text: &str) -> bool {
    let mut depth = 0i32;
    let mut quoted = false;
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            '(' | '[' | '{' if !quoted => depth += 1,
            ')' | ']' | '}' if !quoted => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return false;
        }
    }
    depth == 0
}

/// A name written plain (letters, digits, `_`, not only digits), as opposed to an expression.
pub(super) fn plain_name(text: &str) -> bool {
    let t = text.trim();
    !t.is_empty() && t.chars().all(word_char) && !t.chars().all(|c| digit_value(c).is_some())
}

/// The inside of `(a)` when the outer brackets enclose the whole text; otherwise the text.
pub(super) fn unparen(text: &str) -> &str {
    let t = text.trim();
    if t.starts_with('(') && t.ends_with(')') && balanced(&t[1..t.len() - 1]) {
        t[1..t.len() - 1].trim()
    } else {
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_replaced_whole() {
        assert_eq!(replace_number("عنصر 9 من ق", 9, "3").as_deref(), Some("عنصر 3 من ق"));
        assert_eq!(replace_number("ق[٠]", 0, "1").as_deref(), Some("ق[1]"));
        assert_eq!(replace_number("عنصر 19 من ق9", 9, "3"), None);
        assert_eq!(replace_number("اطبع \"5\" و 5", 5, "2").as_deref(), Some("اطبع \"5\" و 2"));
        assert_eq!(replace_number("ق[1.5]", 1, "2"), None);
    }

    #[test]
    fn the_last_operator_outside_brackets() {
        assert_eq!(last_top_level("10 / (ر / ر)", &["/", "//"]), Some((3, "/")));
        assert_eq!(last_top_level("س // ع", &["/", "//"]), Some((3, "//")));
        assert_eq!(last_top_level("(س / ع)", &["/"]), None);
    }
}
