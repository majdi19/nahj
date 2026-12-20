//! `استخدم طرفية`: what a small terminal game needs (XO, Snake): the screen, the cursor, colors, writing without a new
//! line, one key without Enter, sleeping and the size of the window.
//!
//! Output goes through the program's own output stream (ANSI codes), so it stays in order with `اطبع`; on Windows the
//! console is told to read the codes at the first use. `اقرأ_مفتاح` reads console events (no Enter, no waiting) and answers
//! "" when there is no key or the input is not a console. A hidden cursor is given back at the end of the program (normal
//! end or runtime error: `restore`) and on Ctrl+C (a console handler that then lets Windows end the program).
//! The x64 compiler's twin is `نهج-بنهج/تشغيل-نهج/وحدة_x64_طرفية.nahj` (same names, same messages).
//! In the browser there is no terminal: every function answers a clear error.

#[cfg(not(target_arch = "wasm32"))]
use std::io::Write;

use super::sig;
use crate::interp::{Interp, R};
use crate::span::Span;
use crate::value::*;

pub const MODULE: &str = w!(mod.term);

const CLEAR: &str = w!(lib.term.clear);
const MOVE: &str = w!(lib.term.move);
const HIDE: &str = w!(lib.term.hide);
const SHOW: &str = w!(lib.term.show);
const COLOR: &str = w!(lib.term.color);
const WRITE: &str = w!(lib.term.write);
const KEY: &str = w!(lib.term.key);
const SLEEP: &str = w!(lib.term.sleep);
const SIZE: &str = w!(lib.term.size);
const BIDI: &str = w!(lib.term.bidi);

pub static TERM_FNS: &[BuiltinFn] = &[
    BuiltinFn { name: CLEAR, f: f_clear },
    BuiltinFn { name: MOVE, f: f_move },
    BuiltinFn { name: HIDE, f: f_hide },
    BuiltinFn { name: SHOW, f: f_show },
    BuiltinFn { name: COLOR, f: f_color },
    BuiltinFn { name: WRITE, f: f_write },
    BuiltinFn { name: KEY, f: f_key },
    BuiltinFn { name: SLEEP, f: f_sleep },
    BuiltinFn { name: SIZE, f: f_size },
    BuiltinFn { name: BIDI, f: f_bidi },
];

/// The members that take no value: their name alone runs them, like a user function with no parameters.
pub fn is_nullary(b: &BuiltinFn) -> bool {
    // by the entry of this table (a stable address), so another library's builtin of the same name is never taken
    TERM_FNS.iter().any(|x| std::ptr::eq(x, b) && [CLEAR, HIDE, SHOW, KEY, SIZE].contains(&x.name))
}

/// The color names and their ANSI codes (the x64 module has the same list).
const COLORS: [(&str, &str); 8] =
    [("أحمر", "31"), ("أخضر", "32"), ("أصفر", "33"), ("أزرق", "34"), ("بنفسجي", "35"), ("سماوي", "36"), ("أبيض", "97"), ("رمادي", "90")];

#[cfg(not(target_arch = "wasm32"))]
mod host {
    use std::sync::atomic::{AtomicBool, Ordering};

    /// The program hid the cursor and has not shown it again.
    static HIDDEN: AtomicBool = AtomicBool::new(false);
    /// Colors off, cursor shown.
    pub const RESTORE: &str = "\x1b[0m\x1b[?25h";

    pub fn set_hidden(on: bool) {
        HIDDEN.store(on, Ordering::SeqCst);
    }

    pub fn take_hidden() -> bool {
        HIDDEN.swap(false, Ordering::SeqCst)
    }

    #[cfg(windows)]
    pub use win::{key, prepare, size};

    #[cfg(not(windows))]
    pub fn prepare() {}
    #[cfg(not(windows))]
    pub fn size() -> Option<(i64, i64)> {
        None
    }
    #[cfg(not(windows))]
    pub fn key() -> Result<String, String> {
        Err(concat!("قراءة المفاتيح لا تعمل إلا على ويندوز في هذه النسخة. شغّل البرنامج على ويندوز، أو استخدم «", w!(fn.ask), "» لقراءة سطر كامل.").to_string())
    }

    #[cfg(windows)]
    mod win {
        use std::sync::Once;

        const STD_INPUT: u32 = -10i32 as u32;
        const STD_OUTPUT: u32 = -11i32 as u32;

        /// `INPUT_RECORD` holding a `KEY_EVENT_RECORD` (20 bytes; other kinds of event are only skipped).
        #[repr(C)]
        #[derive(Default)]
        struct InputRecord {
            kind: u16,
            pad: u16,
            down: i32,
            repeat: u16,
            key: u16,
            scan: u16,
            unit: u16,
            control: u32,
        }

        /// `CONSOLE_SCREEN_BUFFER_INFO` as eleven 16-bit fields (the window is fields 5..=8: left, top, right, bottom).
        type ScreenInfo = [i16; 11];

        extern "system" {
            fn GetStdHandle(which: u32) -> isize;
            fn GetConsoleMode(h: isize, mode: *mut u32) -> i32;
            fn SetConsoleMode(h: isize, mode: u32) -> i32;
            fn GetNumberOfConsoleInputEvents(h: isize, count: *mut u32) -> i32;
            fn ReadConsoleInputW(h: isize, record: *mut InputRecord, length: u32, read: *mut u32) -> i32;
            fn GetConsoleScreenBufferInfo(h: isize, info: *mut ScreenInfo) -> i32;
            fn SetConsoleCtrlHandler(handler: Option<unsafe extern "system" fn(u32) -> i32>, add: i32) -> i32;
            fn WriteFile(h: isize, buf: *const u8, len: u32, written: *mut u32, overlapped: *mut u8) -> i32;
        }

        /// Ctrl+C (or closing): give the cursor back, then answer 0 so that Windows ends the program as usual.
        /// Writes with `WriteFile`: the program's thread may hold Rust's own lock of the output.
        unsafe extern "system" fn on_break(_kind: u32) -> i32 {
            if super::take_hidden() {
                let mut written = 0u32;
                let bytes = super::RESTORE.as_bytes();
                // SAFETY: the pointer and length are those of a static string
                unsafe { WriteFile(GetStdHandle(STD_OUTPUT), bytes.as_ptr(), bytes.len() as u32, &mut written, std::ptr::null_mut()) };
            }
            0
        }

        /// Once per process: the console reads ANSI codes, and Ctrl+C is caught.
        pub fn prepare() {
            static ONCE: Once = Once::new();
            ONCE.call_once(|| {
                // SAFETY: plain console calls with a pointer to a local
                unsafe {
                    let out = GetStdHandle(STD_OUTPUT);
                    let mut mode = 0u32;
                    if GetConsoleMode(out, &mut mode) != 0 {
                        // ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING
                        SetConsoleMode(out, mode | 5);
                    }
                    SetConsoleCtrlHandler(Some(on_break), 1);
                }
            });
        }

        /// (rows, columns) of the window; none when the output is not a console.
        pub fn size() -> Option<(i64, i64)> {
            let mut info: ScreenInfo = [0; 11];
            // SAFETY: the buffer has the 22 bytes of the structure
            if unsafe { GetConsoleScreenBufferInfo(GetStdHandle(STD_OUTPUT), &mut info) } == 0 {
                return None;
            }
            Some((i64::from(info[8]) - i64::from(info[6]) + 1, i64::from(info[7]) - i64::from(info[5]) + 1))
        }

        /// The next key waiting in the console, or "" (none, or the input is a pipe or a file). Never waits.
        pub fn key() -> Result<String, String> {
            // SAFETY: plain console calls with pointers to locals of the right layout
            unsafe {
                let input = GetStdHandle(STD_INPUT);
                let mut mode = 0u32;
                if GetConsoleMode(input, &mut mode) == 0 {
                    return Ok(String::new());
                }
                loop {
                    let mut count = 0u32;
                    if GetNumberOfConsoleInputEvents(input, &mut count) == 0 || count == 0 {
                        return Ok(String::new());
                    }
                    let mut r = InputRecord::default();
                    let mut read = 0u32;
                    if ReadConsoleInputW(input, &mut r, 1, &mut read) == 0 || read == 0 {
                        return Ok(String::new());
                    }
                    // key events that go down only
                    if r.kind != 1 || r.down == 0 {
                        continue;
                    }
                    if let Some(name) = super::super::key_name(r.key, r.unit) {
                        return Ok(name);
                    }
                }
            }
        }
    }
}

/// The name of a key from its Windows virtual code and its character; none for keys that say nothing (Shift, F1...).
#[cfg(windows)]
fn key_name(code: u16, unit: u16) -> Option<String> {
    let name = match code {
        0x26 => "أعلى",
        0x28 => "أسفل",
        0x25 => "يسار",
        0x27 => "يمين",
        0x0D => "إدخال",
        0x1B => "هروب",
        0x20 => "مسافة",
        0x08 => "حذف",
        0x09 => "تبويب",
        _ => return char::from_u32(u32::from(unit)).filter(|c| !c.is_control()).map(String::from),
    };
    Some(name.to_string())
}

/// The end of a program (normal or by an error): the cursor comes back if the program left it hidden.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn restore(out: &mut dyn Write) {
    if host::take_hidden() {
        let _ = out.write_all(host::RESTORE.as_bytes());
        let _ = out.flush();
    }
}

/// X026, the message of a native library that rejects its arguments (the x64 module writes the same text).
fn fail<T>(it: &Interp<'_>, name: &str, span: Span, msg: &str) -> R<T> {
    Err(it.x026_native(span, name, MODULE, msg).into())
}

/// Every function starts here: there is a terminal, and it is ready.
#[cfg(not(target_arch = "wasm32"))]
fn start(_it: &Interp<'_>, _name: &str, _span: Span) -> R<()> {
    host::prepare();
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn start(it: &Interp<'_>, name: &str, span: Span) -> R<()> {
    fail(it, name, span, "الطرفية غير متاحة في المتصفح: شغّل البرنامج على الكمبيوتر")
}

fn emit(it: &mut Interp<'_>, text: &str) -> R<Value> {
    let _ = it.io.out.write_all(text.as_bytes());
    Ok(Value::Unit)
}

fn int_arg(it: &Interp<'_>, name: &str, span: Span, v: Option<&Value>) -> R<i64> {
    match crate::stdlib::nlib::int(v.unwrap_or(&Value::Unit)) {
        Ok(n) => Ok(n),
        Err(m) => fail(it, name, span, &m),
    }
}

fn f_clear(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(CLEAR, &a, (0, 0), &[], span)?;
    start(it, CLEAR, span)?;
    emit(it, "\x1b[2J\x1b[3J\x1b[H")
}

fn f_move(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(MOVE, &a, (1, 1), &[(wn!(kw.with), true)], span)?;
    start(it, MOVE, span)?;
    let row = int_arg(it, MOVE, span, a.pos.first())?;
    let col = int_arg(it, MOVE, span, a.prep(wn!(kw.with)))?;
    if row < 1 || col < 1 {
        return fail(it, MOVE, span, "رقم الصف أو العمود غير صحيح، فالعد يبدأ من 1. اكتب رقمًا يبدأ من 1 للصف وللعمود.");
    }
    emit(it, &format!("\x1b[{row};{col}H"))
}

fn f_hide(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(HIDE, &a, (0, 0), &[], span)?;
    start(it, HIDE, span)?;
    #[cfg(not(target_arch = "wasm32"))]
    host::set_hidden(true);
    emit(it, "\x1b[?25l")
}

fn f_show(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(SHOW, &a, (0, 0), &[], span)?;
    start(it, SHOW, span)?;
    #[cfg(not(target_arch = "wasm32"))]
    host::set_hidden(false);
    emit(it, "\x1b[?25h")
}

fn f_color(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(COLOR, &a, (1, 1), &[(wn!(kw.with), true)], span)?;
    start(it, COLOR, span)?;
    let color = match crate::stdlib::nlib::text(a.prep(wn!(kw.with)).unwrap_or(&Value::Unit)) {
        Ok(c) => c,
        Err(m) => return fail(it, COLOR, span, &m),
    };
    let Some((_, code)) = COLORS.iter().find(|(n, _)| *n == color) else {
        let names: Vec<&str> = COLORS.iter().map(|c| c.0).collect();
        return fail(it, COLOR, span, &format!("لا يوجد لون اسمه «{color}». الألوان: {}", names.join(" ")));
    };
    let text = display(a.pos.first().unwrap_or(&Value::Unit));
    Ok(Value::string(format!("\x1b[{code}m{text}\x1b[0m")))
}

fn f_write(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(WRITE, &a, (1, 1), &[], span)?;
    start(it, WRITE, span)?;
    let text = display(a.pos.first().unwrap_or(&Value::Unit));
    emit(it, &text)
}

fn f_key(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(KEY, &a, (0, 0), &[], span)?;
    start(it, KEY, span)?;
    // what was drawn must be on the screen before the player answers it
    let _ = it.io.out.flush();
    #[cfg(not(target_arch = "wasm32"))]
    return match host::key() {
        Ok(k) => Ok(Value::string(k)),
        Err(m) => fail(it, KEY, span, &m),
    };
    #[cfg(target_arch = "wasm32")]
    Ok(Value::str(""))
}

fn f_sleep(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(SLEEP, &a, (1, 1), &[], span)?;
    start(it, SLEEP, span)?;
    let ms = int_arg(it, SLEEP, span, a.pos.first())?;
    if !(0..=2_147_483_647).contains(&ms) {
        return fail(it, SLEEP, span, "المدة التي كتبتها غير صحيحة، والمسموح من 0 إلى 2147483647 ملي ثانية. اكتب مدة ضمن هذا المدى.");
    }
    let _ = it.io.out.flush();
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::sleep(std::time::Duration::from_millis(ms as u64));
    Ok(Value::Unit)
}

fn f_size(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(SIZE, &a, (0, 0), &[], span)?;
    start(it, SIZE, span)?;
    let _ = it.io.out.flush();
    #[cfg(not(target_arch = "wasm32"))]
    let found = host::size();
    #[cfg(target_arch = "wasm32")]
    let found: Option<(i64, i64)> = None;
    let (rows, cols) = found.unwrap_or((25, 80));
    Ok(Value::list(vec![Value::Int(rows), Value::Int(cols)]))
}

/// Arabic shaping and ordering on a console: off, or back to automatic (`crate::arabic_term`).
fn f_bidi(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(BIDI, &a, (1, 1), &[], span)?;
    start(it, BIDI, span)?;
    let Some(Value::Bool(on)) = a.pos.first() else {
        return fail(it, BIDI, span, &format!("تحتاج «{BIDI}» القيمة صح أو خطأ."));
    };
    // what is waiting was written with the old setting
    let _ = it.io.out.flush();
    #[cfg(not(target_arch = "wasm32"))]
    crate::arabic_term::set_enabled(*on);
    #[cfg(target_arch = "wasm32")]
    let _ = on;
    Ok(Value::Unit)
}
