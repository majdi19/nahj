//! The keyword freeze: every word of the frozen list (`قرارات/تجميد-الكلمات.md`) must still be accepted, by the same row of the
//! word table `كلمات.txt`. A rename is fine only when the old word stays as an alias in its row (as «قل» after «اطبع»); removing
//! a word or a row fails here. New words are allowed. The words of the fixtures below are made up on purpose.

use std::collections::{BTreeMap, BTreeSet};

const TABLE: &str = include_str!("../كلمات.txt");
const FROZEN: &str = include_str!("../../قرارات/تجميد-الكلمات.md");
/// The list itself is not edited (dropping a line would hide a removal): its number of rows and FNV-1a of what they say.
const FROZEN_ROWS: usize = 172;
const FROZEN_SUM: u64 = 13799456868234953223;

/// id -> every spelling
type Words = BTreeMap<String, BTreeSet<String>>;

/// The lines `| word | other spellings، … | `id` |` of the note.
fn frozen(note: &str) -> Words {
    note.lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.trim().trim_matches('|').split('|').map(str::trim).collect();
            let id = c.get(2)?.strip_prefix('`')?.strip_suffix('`')?;
            let mut all: BTreeSet<String> = c[1].split('،').map(str::trim).flat_map(str::split_whitespace).map(String::from).collect();
            all.insert(c[0].to_string());
            Some((id.to_string(), all))
        })
        .collect()
}

/// The word table: id | word | accepted | old | forms | first of line (`a=b`) | prose (`~` marks a soft one).
fn table(text: &str) -> Words {
    text.trim_start_matches('\u{FEFF}')
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .map(|l| {
            let mut all = BTreeSet::new();
            let mut cols = l.split('|').map(str::trim);
            let id = cols.next().unwrap_or("").to_string();
            for (k, col) in cols.enumerate() {
                for w in col.split_whitespace() {
                    let w = if k == 4 { w.split('=').next().unwrap_or(w) } else { w };
                    all.insert(w.replace('~', ""));
                }
            }
            (id, all)
        })
        .collect()
}

/// What the table no longer accepts.
fn lost(frozen: &Words, now: &Words) -> Vec<String> {
    let mut bad = vec![];
    for (id, words) in frozen {
        match now.get(id) {
            None => bad.push(format!("{id}: الصف انشال من كلمات.txt")),
            Some(have) => bad.extend(words.difference(have).map(|w| {
                format!("{id}: «{w}» كلمة مجمّدة وما عادت مقبولة. إذا غيّرت الكلمة، خلّي القديمة بخانة «قديمة» (قرارات/تجميد-الكلمات.md)")
            })),
        }
    }
    bad
}

fn sum(words: &Words) -> u64 {
    let text: String = words.iter().map(|(id, w)| format!("{id}:{}\n", w.iter().cloned().collect::<Vec<_>>().join(" "))).collect();
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

#[test]
fn every_frozen_word_is_still_accepted() {
    let bad = lost(&frozen(FROZEN), &table(TABLE));
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn the_frozen_list_was_not_edited() {
    let list = frozen(FROZEN);
    assert_eq!((list.len(), sum(&list)), (FROZEN_ROWS, FROZEN_SUM), "قائمة التجميد تغيّرت: هي ما بتتعدّل");
}

#[test]
fn the_guard_catches_a_rename_without_an_alias_and_a_removal() {
    let list = frozen("| الكلمة | مقبولة كمان | المعرّف |\n|---|---|---|\n| aa | bb، cc | `kw.x` |\n");
    assert_eq!(list.len(), 1);
    let ok = |text: &str| lost(&list, &table(text)).is_empty();
    assert!(ok("kw.x | aa | bb | cc\n"));
    assert!(ok("kw.x | zz | bb | cc aa\n"), "renamed, the old word kept as an alias");
    assert!(ok("kw.x | aa | bb | cc | | | dd~\nkw.y | ee\n"), "new words are allowed");
    assert!(!ok("kw.x | zz | bb | cc\n"), "renamed, the old word dropped");
    assert!(!ok("kw.x | aa | bb\n"), "an alias dropped");
    assert!(!ok("kw.y | aa | bb | cc\n"), "the row removed or its id changed");
}
