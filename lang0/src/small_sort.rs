//! A stable insertion sort for the short lists the tools sort (candidate names, module members, directory entries, formatter
//! edits). The standard library's sort is a big generic routine that gets compiled again for every element type and closure;
//! these lists are tiny, so one small loop does the job and keeps the binary and the wasm smaller (budgets.json).
//! Lists the PROGRAM sorts (`رتّب`) still use the standard sort: they can be large.

use std::cmp::Ordering;

pub fn sort_small<T>(v: &mut [T], mut cmp: impl FnMut(&T, &T) -> Ordering) {
    for i in 1..v.len() {
        let mut j = i;
        while j > 0 && cmp(&v[j - 1], &v[j]) == Ordering::Greater {
            v.swap(j - 1, j);
            j -= 1;
        }
    }
}

/// Shell sort, for the one tool list that can be long (the formatter's edits: tens of thousands in a big file, where the
/// insertion sort above is quadratic), still a fraction of the code of the standard sort. Not stable: give every item a
/// distinct key.
#[cfg(feature = "fmt")]
pub fn sort_long<T: Ord + Copy>(v: &mut [T]) {
    let mut gap = 1;
    while gap < v.len() / 3 {
        gap = gap * 3 + 1;
    }
    while gap > 0 {
        for i in gap..v.len() {
            let x = v[i];
            let mut j = i;
            while j >= gap && v[j - gap] > x {
                v[j] = v[j - gap];
                j -= gap;
            }
            v[j] = x;
        }
        gap /= 3;
    }
}
