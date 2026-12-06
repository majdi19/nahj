//! Raw C-ABI exports for `wasm32-unknown-unknown` (no wasm-bindgen).
//!
//! JS glue protocol:
//!   `alloc(n)` -> ptr to write UTF-8 into; `dealloc(ptr, n)` frees it.
//!   `run(src_ptr, src_len, in_ptr, in_len)` -> ptr to a result buffer laid out as
//!   `[u32 LE length][UTF-8 JSON]`; free it with `dealloc(ptr, 4 + length)`.
//!   JSON: `{"ok":bool,"stdout":"...","diagnostics":"...","diags":[{severity,code,message,help,suggestion,
//!   line,col,endLine,endCol,from,to}]}` (line/col 1-based in chars; from/to are UTF-16 offsets for CodeMirror).
//!   `check(src_ptr, src_len)` -> same buffer layout, parse-only: `{"ok":bool,"diags":[...]}`.
//!   `format(src_ptr, src_len)` -> same layout: `{"ok":bool,"text":"<formatted source>","diags":[...]}` (the editor's
//!   «وحّد التنسيق» button; on `ok:false` the source is unchanged and `diags` says why).
//!   `set_echo_input(0|1|2)` makes `اسأل` echo the answer (2 = wrapped in U+E000/U+E001).
//!   `set_seed(n)` seeds `عشوائي` (otherwise a fixed seed is used).
//!   With the cargo feature `packs` only (off in the web core):
//!   `add_module(name_ptr, name_len, src_ptr, src_len)` -> 1 kept, 0 the name is not one word: a pack for `استخدم` (the web has
//!   no files; see `packs`). `used_modules(src_ptr, src_len)` -> packed JSON array of the names the program imports.
//!   With the feature `lawha` too (the publish module): `draw_len`, `draw_ptr`, `draw_strings`, see `stdlib/lawha.rs`.
//!   `set_clock(unix_secs: f64, tz_offset_secs: i64)` gives the page's wall clock to the `وقت`/`تاريخ` libraries
//!   (without it they answer «غير متاح بالمتصفح»; the clock stays frozen during a run).

use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};

#[cfg(any(feature = "codegen-python", feature = "fmt"))]
use crate::span::SourceMap;
#[cfg(any(feature = "codegen-python", feature = "fmt"))]
use crate::json::{diags_json, json_str};

static SEED: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);

pub fn seed() -> u64 {
    SEED.load(Ordering::Relaxed)
}

static CLOCK_BITS: AtomicU64 = AtomicU64::new(0);
static TZ_OFFSET: AtomicI64 = AtomicI64::new(0);

/// (unix seconds, local UTC offset in seconds) as set by the page; seconds 0.0 = never set.
pub fn clock() -> (f64, i64) {
    (f64::from_bits(CLOCK_BITS.load(Ordering::Relaxed)), TZ_OFFSET.load(Ordering::Relaxed))
}

#[no_mangle]
pub extern "C" fn alloc(n: usize) -> *mut u8 {
    let mut v: Vec<u8> = Vec::with_capacity(n.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

#[no_mangle]
pub unsafe extern "C" fn dealloc(ptr: *mut u8, n: usize) {
    drop(Vec::from_raw_parts(ptr, 0, n.max(1)));
}

pub(crate) fn pack(json: &str) -> *mut u8 {
    let bytes = json.as_bytes();
    let buf = alloc(4 + bytes.len());
    unsafe {
        std::ptr::copy_nonoverlapping((bytes.len() as u32).to_le_bytes().as_ptr(), buf, 4);
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buf.add(4), bytes.len());
    }
    buf
}

/// The core exports (run, check, clock, seed, echo). Left out of the tools-only module (`lang0-tools.wasm`).
#[cfg(not(feature = "wasm-tools"))]
mod core_api {
    use std::io::Cursor;
    use std::sync::atomic::Ordering;

    use super::{alloc, pack, CLOCK_BITS, SEED, TZ_OFFSET};
    use crate::json::diags_json;
    use crate::span::SourceMap;
    use crate::Io;

    /// The page tells the engine the wall clock before a run: `set_clock(Date.now()/1000, -tzMinutes*60)`.
    #[no_mangle]
    pub extern "C" fn set_clock(unix_secs: f64, tz_offset_secs: i64) {
        CLOCK_BITS.store(unix_secs.to_bits(), Ordering::Relaxed);
        TZ_OFFSET.store(tz_offset_secs, Ordering::Relaxed);
    }

    #[no_mangle]
    pub extern "C" fn set_seed(n: u64) {
        SEED.store(n, Ordering::Relaxed);
    }

    /// 0 = `اسأل` does not echo the answer (default), 1 = prints answer + newline, 2 = marked (U+E000/U+E001).
    #[no_mangle]
    pub extern "C" fn set_echo_input(mode: u32) {
        crate::stdlib::set_echo_input(mode.min(2) as u8);
    }

    /// 1 = run programs on the bytecode VM (default; the tree interpreter still takes what the VM cannot compile), 0 = tree interpreter.
    #[no_mangle]
    pub extern "C" fn set_vm(on: u32) {
        crate::vm::set_enabled(on != 0);
    }

    fn check_text(src: &str) -> String {
        let src = src.strip_prefix('\u{FEFF}').unwrap_or(src).to_string();
        let mut sm = SourceMap::new();
        let id = sm.add(crate::config::PROGRAM_FILE, src);
        let r = crate::check_source(&sm, id);
        let mut j = String::from("{\"ok\":");
        j.push_str(if r.is_ok() { "true" } else { "false" });
        j.push_str(",\"diags\":");
        // the warnings of the program come with the errors (and never make `ok` false)
        let mut all = crate::warnings(&sm, id);
        all.extend(r.err().unwrap_or_default());
        diags_json(&all, &sm, id, &mut j);
        j.push('}');
        j
    }

    #[no_mangle]
    pub unsafe extern "C" fn check(src_ptr: *const u8, src_len: usize) -> *mut u8 {
        let src = String::from_utf8_lossy(std::slice::from_raw_parts(src_ptr, src_len)).into_owned();
        pack(&check_text(&src))
    }

    #[cfg(feature = "packs")]
    #[no_mangle]
    pub unsafe extern "C" fn add_module(name_ptr: *const u8, name_len: usize, src_ptr: *const u8, src_len: usize) -> u32 {
        let name = String::from_utf8_lossy(std::slice::from_raw_parts(name_ptr, name_len));
        let src = String::from_utf8_lossy(std::slice::from_raw_parts(src_ptr, src_len));
        crate::packs::add(&name, &src) as u32
    }

    #[cfg(feature = "packs")]
    #[no_mangle]
    pub unsafe extern "C" fn used_modules(src_ptr: *const u8, src_len: usize) -> *mut u8 {
        let src = String::from_utf8_lossy(std::slice::from_raw_parts(src_ptr, src_len));
        let mut j = String::from("[");
        for (i, name) in crate::packs::used_names(&src).iter().enumerate() {
            if i > 0 {
                j.push(',');
            }
            crate::json::json_str(name, &mut j);
        }
        j.push(']');
        pack(&j)
    }

    fn run_text(src: &str, stdin: &str) -> String {
        let src = src.strip_prefix('\u{FEFF}').unwrap_or(src).to_string();
        let mut sm = SourceMap::new();
        let id = sm.add(crate::config::PROGRAM_FILE, src);
        let mut input = Cursor::new(stdin.as_bytes().to_vec());
        let mut out = crate::wasm_repl::HostOut::default();
        let warns = crate::warnings(&sm, id);
        #[cfg(feature = "lawha")]
        crate::stdlib::lawha::clear();
        let result = crate::run_source(&mut sm, id, &mut Io { input: &mut input, out: &mut out });
        crate::json::run_report_with(Some(&String::from_utf8_lossy(&out.buf)), &result, &warns, &sm, id)
    }

    #[no_mangle]
    pub unsafe extern "C" fn run(src_ptr: *const u8, src_len: usize, in_ptr: *const u8, in_len: usize) -> *mut u8 {
        let src = String::from_utf8_lossy(std::slice::from_raw_parts(src_ptr, src_len)).into_owned();
        let stdin = String::from_utf8_lossy(std::slice::from_raw_parts(in_ptr, in_len)).into_owned();
        let json = run_text(&src, &stdin);
        let bytes = json.as_bytes();
        let buf = alloc(4 + bytes.len());
        std::ptr::copy_nonoverlapping((bytes.len() as u32).to_le_bytes().as_ptr(), buf, 4);
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buf.add(4), bytes.len());
        buf
    }

}

/// `to_python(src_ptr, src_len, flags)` -> same packed buffer as `check`/`run`:
/// `{"ok":bool,"python":"...","diags":[...]}`. `flags`: bit 0 = Codeforces mode (`--مسابقة`),
/// bit 1 = strict mode (`--صارم`: identical errors for non-boolean conditions).
#[cfg(feature = "codegen-python")]
fn to_python_text(src: &str, flags: u32) -> String {
    let src = src.strip_prefix('\u{FEFF}').unwrap_or(src).to_string();
    let mut sm = SourceMap::new();
    let id = sm.add(crate::config::PROGRAM_FILE, src);
    let opts = crate::codegen::python::Options { contest: flags & 1 != 0, strict: flags & 2 != 0 };
    let r = crate::codegen::python::transpile_source(&sm.get(id).text, id, opts);
    let mut j = String::from("{\"ok\":");
    match r {
        Ok(code) => {
            j.push_str("true,\"python\":");
            json_str(&code, &mut j);
            j.push_str(",\"diags\":[]}");
        }
        Err(d) => {
            j.push_str("false,\"python\":\"\",\"diags\":");
            diags_json(&d, &sm, id, &mut j);
            j.push('}');
        }
    }
    j
}

#[cfg(feature = "codegen-python")]
#[no_mangle]
pub unsafe extern "C" fn to_python(src_ptr: *const u8, src_len: usize, flags: u32) -> *mut u8 {
    let src = String::from_utf8_lossy(std::slice::from_raw_parts(src_ptr, src_len)).into_owned();
    pack(&to_python_text(&src, flags))
}

/// `format(src_ptr, src_len)` -> packed `{"ok":bool,"text":"...","diags":[...]}` (see the header).
#[cfg(feature = "fmt")]
fn format_text(src: &str, style: crate::fmt::Style) -> String {
    let src = src.strip_prefix('\u{FEFF}').unwrap_or(src).to_string();
    let mut sm = SourceMap::new();
    let id = sm.add(crate::config::PROGRAM_FILE, src);
    let mut j = String::from("{\"ok\":");
    match crate::fmt::format_with(&sm.get(id).text, style) {
        Ok(t) => {
            j.push_str("true,\"text\":");
            json_str(&t, &mut j);
            j.push_str(",\"diags\":[]}");
        }
        Err(d) => {
            j.push_str("false,\"text\":");
            json_str(&sm.get(id).text, &mut j);
            j.push_str(",\"diags\":");
            diags_json(&d, &sm, id, &mut j);
            j.push('}');
        }
    }
    j
}

#[cfg(feature = "fmt")]
#[export_name = "format"]
pub unsafe extern "C" fn format_export(src_ptr: *const u8, src_len: usize) -> *mut u8 {
    let src = String::from_utf8_lossy(std::slice::from_raw_parts(src_ptr, src_len)).into_owned();
    pack(&format_text(&src, crate::fmt::Style::Keep))
}

/// `format_style(src_ptr, src_len, style)`: `format` in a style (1 = short, 2 = prose, anything else = the plain formatter).
#[cfg(feature = "fmt")]
#[export_name = "format_style"]
pub unsafe extern "C" fn format_style_export(src_ptr: *const u8, src_len: usize, style: u32) -> *mut u8 {
    let src = String::from_utf8_lossy(std::slice::from_raw_parts(src_ptr, src_len)).into_owned();
    let style = match style {
        1 => crate::fmt::Style::Short,
        2 => crate::fmt::Style::Prose,
        _ => crate::fmt::Style::Keep,
    };
    pack(&format_text(&src, style))
}
