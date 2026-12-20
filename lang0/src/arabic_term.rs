//! Arabic on a Windows terminal. Windows Terminal and conhost have no right-to-left layout of their own that a program can
//! rely on, so when the output is a real console each line is rewritten before it is written: letters become their
//! presentation forms (U+FB50..U+FEFF, lam-alef included) and the line is put in visual order (a small UAX #9: no
//! explicit embeddings or isolates). Files, pipes and other systems get the text byte for byte.
//!
//! * A line is the text between newlines, `\r` and cursor codes; color codes (`ESC[..m`) stay on their characters.
//! * The direction of a line is that of its first letter. Spaces at both ends stay where they are (terminals align left).
//! * conhost draws presentation forms with its default font only when the run has a zero-width control: a ZWNJ at the end
//!   of every colored run that has Arabic (in place of its last space when there is one).
//! * `NAHJ_BIDI=0` switches it off, `1` forces it on (also for pipes, as in Windows Terminal), `conhost` forces the
//!   conhost form. `ترتيب_العربية` of «طرفية» switches it off and on from a program.
//!
//! The x64 compiler's twin is `نهج-بنهج/تشغيل-نهج/وحدة_x64_عربي.nahj`: the two must give the same bytes.

use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

const ZWNJ: char = '\u{200C}';
const ESC: char = '\u{1B}';

// ---------------------------------------------------------------- when

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    /// Write the text as it is.
    Logical,
    /// Visual order and presentation forms.
    Visual,
    /// The same, with what classic conhost needs.
    Conhost,
}

static OFF: AtomicBool = AtomicBool::new(false);

/// The program's own switch (`ترتيب_العربية`).
pub fn set_enabled(on: bool) {
    OFF.store(!on, Ordering::SeqCst);
}

fn detect() -> Mode {
    match std::env::var("NAHJ_BIDI").as_deref() {
        Ok("0") => Mode::Logical,
        Ok("1") => Mode::Visual,
        Ok("conhost") => Mode::Conhost,
        _ => console_mode(),
    }
}

#[cfg(windows)]
fn console_mode() -> Mode {
    extern "system" {
        fn GetStdHandle(which: u32) -> isize;
        fn GetConsoleMode(h: isize, mode: *mut u32) -> i32;
        fn GetConsoleWindow() -> isize;
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetClassNameW(window: isize, name: *mut u16, max: i32) -> i32;
    }
    let mut mode = 0u32;
    // SAFETY: plain console calls with pointers to locals of the stated size
    unsafe {
        if GetConsoleMode(GetStdHandle(-11i32 as u32), &mut mode) == 0 {
            return Mode::Logical;
        }
        let mut name = [0u16; 64];
        let n = GetClassNameW(GetConsoleWindow(), name.as_mut_ptr(), 64).max(0) as usize;
        // a terminal behind ConPTY answers «PseudoConsoleWindow»
        if String::from_utf16_lossy(&name[..n]) == "ConsoleWindowClass" {
            Mode::Conhost
        } else {
            Mode::Visual
        }
    }
}

#[cfg(not(windows))]
fn console_mode() -> Mode {
    Mode::Logical
}

/// How the program's output is written now.
pub fn mode() -> Mode {
    static FOUND: OnceLock<Mode> = OnceLock::new();
    if OFF.load(Ordering::SeqCst) {
        return Mode::Logical;
    }
    *FOUND.get_or_init(detect)
}

/// The program's standard output: holds a line until its end (or a flush) and writes it in the console's order.
pub struct ArabicOut<W: Write> {
    inner: W,
    line: Vec<u8>,
}

impl<W: Write> ArabicOut<W> {
    pub fn new(inner: W) -> Self {
        ArabicOut { inner, line: Vec::new() }
    }

    fn emit(&mut self, upto: usize) -> io::Result<()> {
        if upto == 0 {
            return Ok(());
        }
        let text = String::from_utf8_lossy(&self.line[..upto]);
        let out = render(&text, mode() == Mode::Conhost);
        self.line.drain(..upto);
        self.inner.write_all(out.as_bytes())
    }
}

impl<W: Write> Write for ArabicOut<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if mode() == Mode::Logical {
            // ما حُجز قبل الإطفاء يخرج أولًا ليبقى ترتيب المخرجات كما كُتب
            self.emit(self.line.len())?;
            return self.inner.write(buf);
        }
        self.line.extend_from_slice(buf);
        let end = self.line.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
        self.emit(end)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.emit(self.line.len())?;
        self.inner.flush()
    }
}

impl<W: Write> Drop for ArabicOut<W> {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

// ---------------------------------------------------------------- the text

/// A whole piece of output: cut at newlines and at codes that move the cursor, and each part laid out alone.
pub fn render(text: &str, conhost: bool) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut start = 0;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let mut cut = 0;
        if c == '\n' || c == '\r' {
            cut = 1;
        } else if c == ESC {
            let n = escape_len(&chars[i..]);
            if chars[i + n - 1] != 'm' || n < 3 {
                cut = n;
            } else {
                i += n;
                continue;
            }
        }
        if cut == 0 {
            i += 1;
            continue;
        }
        line(&chars[start..i], conhost, &mut out);
        out.extend(&chars[i..i + cut]);
        i += cut;
        start = i;
    }
    line(&chars[start..], conhost, &mut out);
    out
}

/// The length of the code that starts at `s[0] == ESC`.
fn escape_len(s: &[char]) -> usize {
    if s.get(1) != Some(&'[') {
        return s.len().min(2);
    }
    let end = s.iter().skip(2).position(|&c| ('\u{40}'..='\u{7E}').contains(&c));
    end.map_or(s.len(), |p| p + 3)
}

/// A character with the color codes that are on when it is written.
#[derive(Clone)]
struct Cell {
    c: char,
    color: String,
}

fn line(s: &[char], conhost: bool, out: &mut String) {
    if !s.iter().any(|&c| matches!(class(c), Class::R | Class::AL)) {
        out.extend(s);
        return;
    }
    // codes before the first character and after the last one stay where they are, unless colors change inside
    let mut a = 0;
    while a < s.len() && s[a] == ESC {
        a += escape_len(&s[a..]);
    }
    let mut b = a;
    let mut i = a;
    while i < s.len() {
        if s[i] == ESC {
            i += escape_len(&s[i..]);
        } else {
            i += 1;
            b = i;
        }
    }
    let (head_codes, s, tail_codes) = if s[a..b].contains(&ESC) { (&s[..0], s, &s[..0]) } else { (&s[..a], &s[a..b], &s[b..]) };
    out.extend(head_codes);
    let mut cells: Vec<Cell> = Vec::new();
    let mut color = String::new();
    let mut i = 0;
    while i < s.len() {
        if s[i] == ESC {
            let n = escape_len(&s[i..]);
            let code: String = s[i..i + n].iter().collect();
            if code == "\x1b[0m" || code == "\x1b[m" {
                color.clear();
            } else {
                color.push_str(&code);
            }
            i += n;
            continue;
        }
        cells.push(Cell { c: s[i], color: color.clone() });
        i += 1;
    }
    let last = color;
    let shaped = shape(&cells);
    // spaces at both ends keep their places
    let blank = |c: &Cell| c.c == ' ' || c.c == '\t';
    let head = shaped.iter().take_while(|c| blank(c)).count();
    let tail = shaped[head..].iter().rev().take_while(|c| blank(c)).count();
    let body = &shaped[head..shaped.len() - tail];
    let mut visual: Vec<Cell> = shaped[..head].to_vec();
    visual.extend(reorder(body));
    visual.extend_from_slice(&shaped[shaped.len() - tail..]);
    visual.retain(|c| !is_control(c.c));
    paint(&visual, &last, conhost, out);
    out.extend(tail_codes);
}

/// Writes the cells with their color codes, and leaves the terminal in the color the line ended with.
fn paint(cells: &[Cell], last: &str, conhost: bool, out: &mut String) {
    let mut on = String::new();
    let mut i = 0;
    while i < cells.len() {
        let color = &cells[i].color;
        let mut run = String::new();
        while i < cells.len() && cells[i].color == *color {
            run.push(cells[i].c);
            i += 1;
        }
        if conhost && run.chars().any(is_form) {
            if run.ends_with(' ') {
                run.pop();
            }
            run.push(ZWNJ);
        }
        switch(&mut on, color, out);
        out.push_str(&run);
    }
    switch(&mut on, last, out);
}

fn switch(on: &mut String, to: &str, out: &mut String) {
    if on != to {
        if !on.is_empty() {
            out.push_str("\x1b[0m");
        }
        out.push_str(to);
        *on = to.to_string();
    }
}

fn is_form(c: char) -> bool {
    matches!(c, '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFC}')
}

/// Direction controls and joiners: they did their work and take no place on the screen.
fn is_control(c: char) -> bool {
    matches!(c, '\u{061C}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

// ---------------------------------------------------------------- shaping

#[derive(Clone, Copy, PartialEq)]
enum Join {
    /// Joins both sides.
    Dual,
    /// Joins the letter before it only.
    Right,
    /// Makes its neighbours join (tatweel, ZWJ).
    Cause,
    /// A mark: joining looks through it.
    Mark,
    None,
}

/// The letters with forms: (letter, isolated, final, initial, medial); 0 where there is none.
const FORMS: [(u32, u32, u32, u32, u32); 43] = [
    (0x621, 0xFE80, 0, 0, 0),
    (0x622, 0xFE81, 0xFE82, 0, 0),
    (0x623, 0xFE83, 0xFE84, 0, 0),
    (0x624, 0xFE85, 0xFE86, 0, 0),
    (0x625, 0xFE87, 0xFE88, 0, 0),
    (0x626, 0xFE89, 0xFE8A, 0xFE8B, 0xFE8C),
    (0x627, 0xFE8D, 0xFE8E, 0, 0),
    (0x628, 0xFE8F, 0xFE90, 0xFE91, 0xFE92),
    (0x629, 0xFE93, 0xFE94, 0, 0),
    (0x62A, 0xFE95, 0xFE96, 0xFE97, 0xFE98),
    (0x62B, 0xFE99, 0xFE9A, 0xFE9B, 0xFE9C),
    (0x62C, 0xFE9D, 0xFE9E, 0xFE9F, 0xFEA0),
    (0x62D, 0xFEA1, 0xFEA2, 0xFEA3, 0xFEA4),
    (0x62E, 0xFEA5, 0xFEA6, 0xFEA7, 0xFEA8),
    (0x62F, 0xFEA9, 0xFEAA, 0, 0),
    (0x630, 0xFEAB, 0xFEAC, 0, 0),
    (0x631, 0xFEAD, 0xFEAE, 0, 0),
    (0x632, 0xFEAF, 0xFEB0, 0, 0),
    (0x633, 0xFEB1, 0xFEB2, 0xFEB3, 0xFEB4),
    (0x634, 0xFEB5, 0xFEB6, 0xFEB7, 0xFEB8),
    (0x635, 0xFEB9, 0xFEBA, 0xFEBB, 0xFEBC),
    (0x636, 0xFEBD, 0xFEBE, 0xFEBF, 0xFEC0),
    (0x637, 0xFEC1, 0xFEC2, 0xFEC3, 0xFEC4),
    (0x638, 0xFEC5, 0xFEC6, 0xFEC7, 0xFEC8),
    (0x639, 0xFEC9, 0xFECA, 0xFECB, 0xFECC),
    (0x63A, 0xFECD, 0xFECE, 0xFECF, 0xFED0),
    (0x641, 0xFED1, 0xFED2, 0xFED3, 0xFED4),
    (0x642, 0xFED5, 0xFED6, 0xFED7, 0xFED8),
    (0x643, 0xFED9, 0xFEDA, 0xFEDB, 0xFEDC),
    (0x644, 0xFEDD, 0xFEDE, 0xFEDF, 0xFEE0),
    (0x645, 0xFEE1, 0xFEE2, 0xFEE3, 0xFEE4),
    (0x646, 0xFEE5, 0xFEE6, 0xFEE7, 0xFEE8),
    (0x647, 0xFEE9, 0xFEEA, 0xFEEB, 0xFEEC),
    (0x648, 0xFEED, 0xFEEE, 0, 0),
    (0x649, 0xFEEF, 0xFEF0, 0xFBE8, 0xFBE9),
    (0x64A, 0xFEF1, 0xFEF2, 0xFEF3, 0xFEF4),
    (0x67E, 0xFB56, 0xFB57, 0xFB58, 0xFB59),
    (0x686, 0xFB7A, 0xFB7B, 0xFB7C, 0xFB7D),
    (0x698, 0xFB8A, 0xFB8B, 0, 0),
    (0x6A4, 0xFB6A, 0xFB6B, 0xFB6C, 0xFB6D),
    (0x6A9, 0xFB8E, 0xFB8F, 0xFB90, 0xFB91),
    (0x6AF, 0xFB92, 0xFB93, 0xFB94, 0xFB95),
    (0x6CC, 0xFBFC, 0xFBFD, 0xFBFE, 0xFBFF),
];

fn forms(c: char) -> Option<(u32, u32, u32, u32, u32)> {
    FORMS.iter().find(|f| f.0 == u32::from(c)).copied()
}

fn join(c: char) -> Join {
    if let Some((letter, _, fin, ini, _)) = forms(c) {
        return match (letter, fin, ini) {
            (_, 0, _) => Join::None,
            (_, _, 0) => Join::Right,
            _ => Join::Dual,
        };
    }
    match c {
        '\u{640}' | '\u{200D}' => Join::Cause,
        _ if class(c) == Class::NSM => Join::Mark,
        _ => Join::None,
    }
}

/// Letters to presentation forms, in logical order; lam and alef become one.
fn shape(cells: &[Cell]) -> Vec<Cell> {
    let n = cells.len();
    let mut out = Vec::with_capacity(n);
    // whether the letter before (marks skipped) joins forward
    let mut open = false;
    let mut taken = vec![false; n];
    for i in 0..n {
        if taken[i] {
            continue;
        }
        let c = cells[i].c;
        let j = join(c);
        if j == Join::Mark {
            out.push(cells[i].clone());
            continue;
        }
        let Some((_, iso, fin, ini, med)) = forms(c) else {
            open = j == Join::Cause;
            out.push(cells[i].clone());
            continue;
        };
        let mut k = i + 1;
        while k < n && join(cells[k].c) == Join::Mark {
            k += 1;
        }
        let before = open && matches!(j, Join::Dual | Join::Right);
        // lam + alef
        let ligature = match (c, cells.get(k).map(|x| x.c)) {
            ('\u{644}', Some('\u{622}')) => 0xFEF5,
            ('\u{644}', Some('\u{623}')) => 0xFEF7,
            ('\u{644}', Some('\u{625}')) => 0xFEF9,
            ('\u{644}', Some('\u{627}')) => 0xFEFB,
            _ => 0,
        };
        let code = if ligature != 0 {
            taken[k] = true;
            open = false;
            ligature + u32::from(before)
        } else {
            let after = j == Join::Dual && matches!(cells.get(k).map(|x| join(x.c)), Some(Join::Dual | Join::Right | Join::Cause));
            open = j == Join::Dual;
            match (before, after) {
                (true, true) => med,
                (true, false) => fin,
                (false, true) => ini,
                (false, false) => iso,
            }
        };
        out.push(Cell { c: char::from_u32(code).unwrap_or(c), color: cells[i].color.clone() });
    }
    out
}

// ---------------------------------------------------------------- order (UAX #9)

#[derive(Clone, Copy, PartialEq, Debug)]
#[allow(clippy::upper_case_acronyms)]
enum Class {
    L,
    R,
    AL,
    EN,
    ES,
    ET,
    AN,
    CS,
    NSM,
    /// Tab.
    S,
    /// Spaces, symbols and punctuation.
    ON,
}

fn class(c: char) -> Class {
    use Class::*;
    let u = u32::from(c);
    match u {
        0x09 => S,
        0x30..=0x39 => EN,
        0x41..=0x5A | 0x61..=0x7A => L,
        0x2B | 0x2D => ES,
        0x23..=0x25 => ET,
        0x2C | 0x2E | 0x2F | 0x3A | 0xA0 => CS,
        0xB0 | 0xB1 | 0xA2..=0xA5 => ET,
        0x00..=0xA9 => ON,
        0xAA => L,
        0xB2 | 0xB3 | 0xB9 => EN,
        0xAB..=0xBF | 0xD7 | 0xF7 => ON,
        0x300..=0x36F => NSM,
        0x591..=0x5BD | 0x5BF | 0x5C1 | 0x5C2 | 0x5C4 | 0x5C5 | 0x5C7 => NSM,
        0x590..=0x5FF => R,
        0x600..=0x605 => AN,
        0x606 | 0x607 | 0x60E | 0x60F => ON,
        0x609 | 0x60A | 0x66A => ET,
        0x60C => CS,
        0x610..=0x61A | 0x64B..=0x65F | 0x670 | 0x6D6..=0x6DC | 0x6DF..=0x6E4 | 0x6E7 | 0x6E8 | 0x6EA..=0x6ED => NSM,
        0x660..=0x669 | 0x66B | 0x66C | 0x6DD => AN,
        0x6F0..=0x6F9 => EN,
        0x6DE | 0x6E9 => ON,
        0x600..=0x6FF | 0x750..=0x77F | 0x8A0..=0x8C9 | 0xFB50..=0xFDFF | 0xFE70..=0xFEFE => AL,
        0x200E => L,
        0x200F => R,
        0x2030..=0x2034 | 0x20A0..=0x20CF => ET,
        0x2000..=0x2BFF | 0x3000..=0x3004 | 0x1F000..=0x1FAFF => ON,
        _ => L,
    }
}

fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        '‹' => '›',
        '›' => '‹',
        _ => c,
    }
}

/// The cells of one line (no space at its ends) in the order they appear from left to right.
fn reorder(cells: &[Cell]) -> Vec<Cell> {
    use Class::*;
    let n = cells.len();
    if n == 0 {
        return Vec::new();
    }
    let base: u8 = match cells.iter().map(|c| class(c.c)).find(|k| matches!(k, L | R | AL)) {
        Some(R | AL) => 1,
        _ => 0,
    };
    let dir = if base == 1 { R } else { L };
    let mut t: Vec<Class> = cells.iter().map(|c| class(c.c)).collect();
    // W1: a mark takes the class before it
    for i in 0..n {
        if t[i] == NSM {
            t[i] = if i == 0 { dir } else { t[i - 1] };
        }
    }
    // W2, W3: digits after Arabic letters are Arabic; Arabic letters are right to left
    let mut strong = dir;
    for k in t.iter_mut() {
        match *k {
            L | R | AL => strong = *k,
            EN if strong == AL => *k = AN,
            _ => {}
        }
    }
    for k in t.iter_mut() {
        if *k == AL {
            *k = R;
        }
    }
    // W4: one separator between two numbers
    for i in 1..n.saturating_sub(1) {
        if (t[i] == ES || t[i] == CS) && t[i - 1] == EN && t[i + 1] == EN {
            t[i] = EN;
        } else if t[i] == CS && t[i - 1] == AN && t[i + 1] == AN {
            t[i] = AN;
        }
    }
    // W5: terminators next to a number
    let mut i = 0;
    while i < n {
        if t[i] != ET {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < n && t[j] == ET {
            j += 1;
        }
        if (i > 0 && t[i - 1] == EN) || (j < n && t[j] == EN) {
            t[i..j].fill(EN);
        }
        i = j;
    }
    // W6, W7
    let mut strong = dir;
    for k in t.iter_mut() {
        match *k {
            ES | ET | CS => *k = ON,
            L | R => strong = *k,
            EN if strong == L => *k = L,
            _ => {}
        }
    }
    brackets(cells, &mut t, dir);
    // N1, N2: neutrals take the direction around them, else the line's
    let side = |k: Class| if k == L { L } else { R };
    let mut i = 0;
    while i < n {
        if !matches!(t[i], ON | S) {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < n && matches!(t[j], ON | S) {
            j += 1;
        }
        let before = if i == 0 { dir } else { side(t[i - 1]) };
        let after = if j == n { dir } else { side(t[j]) };
        t[i..j].fill(if before == after { before } else { dir });
        i = j;
    }
    // I1, I2
    let mut level: Vec<u8> = t
        .iter()
        .map(|&k| match (base, k) {
            (0, R) => 1,
            (0, AN | EN) => 2,
            (1, L | AN | EN) => 2,
            _ => base,
        })
        .collect();
    // L1: a tab and the spaces before it stay at the line's level
    for i in 0..n {
        if cells[i].c == '\t' {
            level[i] = base;
            let mut j = i;
            while j > 0 && cells[j - 1].c == ' ' {
                j -= 1;
                level[j] = base;
            }
        }
    }
    // a letter and its marks move as one
    let mut groups: Vec<(u8, Vec<Cell>)> = Vec::new();
    for i in 0..n {
        let mut cell = cells[i].clone();
        match groups.last_mut() {
            Some(g) if class(cell.c) == NSM => g.1.push(cell),
            _ => {
                if level[i] % 2 == 1 {
                    cell.c = mirror(cell.c);
                }
                groups.push((level[i], vec![cell]));
            }
        }
    }
    // L2
    let top = groups.iter().map(|g| g.0).max().unwrap_or(0);
    for lvl in (1..=top).rev() {
        let mut i = 0;
        while i < groups.len() {
            if groups[i].0 < lvl {
                i += 1;
                continue;
            }
            let mut j = i;
            while j < groups.len() && groups[j].0 >= lvl {
                j += 1;
            }
            groups[i..j].reverse();
            i = j;
        }
    }
    groups.into_iter().flat_map(|g| g.1).collect()
}

/// N0: the two brackets of a pair get the same direction.
fn brackets(cells: &[Cell], t: &mut [Class], dir: Class) {
    use Class::*;
    let mut stack: Vec<(char, usize)> = Vec::new();
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (i, cell) in cells.iter().enumerate() {
        if t[i] != ON {
            continue;
        }
        match cell.c {
            '(' | '[' | '{' => stack.push((mirror(cell.c), i)),
            ')' | ']' | '}' => {
                if let Some(at) = stack.iter().rposition(|s| s.0 == cell.c) {
                    pairs.push((stack[at].1, i));
                    stack.truncate(at);
                }
            }
            _ => {}
        }
    }
    pairs.sort_unstable();
    let strong = |k: Class| match k {
        L => Some(L),
        R | EN | AN => Some(R),
        _ => None,
    };
    let other = if dir == L { R } else { L };
    for (open, close) in pairs {
        let inside = &t[open + 1..close];
        let found = if inside.iter().any(|&k| strong(k) == Some(dir)) {
            Some(dir)
        } else if inside.iter().any(|&k| strong(k) == Some(other)) {
            let before = t[..open].iter().rev().find_map(|&k| strong(k)).unwrap_or(dir);
            Some(if before == other { other } else { dir })
        } else {
            None
        };
        if let Some(k) = found {
            t[open] = k;
            t[close] = k;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::render;

    #[test]
    fn known_lines() {
        // «الفائز: O»: the Latin letter at the left, then the colon, then the word right to left in its forms
        let win = "\u{FEB0}\u{FE8B}\u{FE8E}\u{FED4}\u{FEDF}\u{FE8D}";
        assert_eq!(render("الفائز: O\n", false), format!("O :{win}\n"));
        // classic conhost: one zero-width control at the end of the run
        assert_eq!(render("الفائز: O\n", true), format!("O :{win}\u{200C}\n"));
        // lam-alef, digits keep their order, brackets mirror
        assert_eq!(render("لا (12)", false), "(12) \u{FEFB}");
        // marks stay after their letter
        assert_eq!(render("مُحمد", false), "\u{FEAA}\u{FEE4}\u{FEA4}\u{FEE3}\u{64F}");
        // no Arabic: untouched, also with codes
        assert_eq!(render("a (1) \x1b[31mX\x1b[0m\n", true), "a (1) \x1b[31mX\x1b[0m\n");
        // a Latin line with an Arabic word stays left to right
        assert_eq!(render("x = دب;", false), "x = \u{FE8F}\u{FEA9};");
        // the spaces at the ends stay
        assert_eq!(render("  دب 5  ", false), "  5 \u{FE8F}\u{FEA9}  ");
    }

    #[test]
    fn colors_move_with_their_letters() {
        let out = render("دور: \x1b[31mX\x1b[0m", false);
        assert_eq!(out, "\x1b[31mX\x1b[0m :\u{FEAD}\u{FEED}\u{FEA9}");
        // codes around the text stay around it
        assert_eq!(render("\x1b[32mدب\x1b[0m", false), "\x1b[32m\u{FE8F}\u{FEA9}\x1b[0m");
        // a cursor code ends the line before it
        assert_eq!(render("دب\x1b[2;1Hدب", false), "\u{FE8F}\u{FEA9}\x1b[2;1H\u{FE8F}\u{FEA9}");
    }
}
