//! Wasm exports of the REPL session (kept in this one small file so it can move to the tools module if the core
//! budget ever needs it). The session lives in the worker (wasm linear memory) for the whole page life.
//!
//!   `session_run(src_ptr, src_len, in_ptr, in_len)` -> packed JSON exactly like `run` (incl. `needsInput`), but the
//!   program's top-level names stay in the session for the REPL lines that follow.
//!   `repl_eval(src_ptr, src_len, flags)` -> packed `{"ok","stdout","value":str|null,"def","incomplete","diagnostics","diags"}`;
//!   flags bit 0 = dry: only report `incomplete` (parse, no execution).
//!   `repl_reset()` forgets the session.

use std::cell::RefCell;
use std::io::{Cursor, Write};

use crate::repl::{eval_report, EvalResult, Session};
use crate::wasm::pack;
use crate::Io;

extern "C" {
    /// Host import (`env.nahj_out(ptr, len)`): the bytes the program just printed, while it is still running. The page keeps them,
    /// so stopping an endless loop (killing the worker) does not lose what it had printed.
    fn nahj_out(ptr: *const u8, len: usize);
}

/// The program's stdout: collected for the report AND handed to the host as it is written.
#[derive(Default)]
pub(crate) struct HostOut {
    pub buf: Vec<u8>,
}

impl Write for HostOut {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.buf.extend_from_slice(b);
        #[cfg(feature = "lawha")]
        crate::stdlib::lawha::printed(b);
        if !b.is_empty() {
            unsafe { nahj_out(b.as_ptr(), b.len()) };
        }
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

thread_local! {
    static SESSION: RefCell<Session> = RefCell::new(Session::new());
}

fn text(ptr: *const u8, len: usize) -> String {
    String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(ptr, len) }).into_owned()
}

#[no_mangle]
pub extern "C" fn repl_reset() {
    SESSION.with(|s| s.borrow_mut().reset());
}

#[no_mangle]
pub unsafe extern "C" fn session_run(src_ptr: *const u8, src_len: usize, in_ptr: *const u8, in_len: usize) -> *mut u8 {
    let (src, stdin) = (text(src_ptr, src_len), text(in_ptr, in_len));
    #[cfg(feature = "lawha")]
    crate::stdlib::lawha::clear();
    let json = SESSION.with(|s| {
        let mut s = s.borrow_mut();
        let mut input = Cursor::new(stdin.into_bytes());
        let mut out = HostOut::default();
        let (r, id) = s.run_program(&src, crate::config::PROGRAM_FILE, &mut Io { input: &mut input, out: &mut out });
        crate::json::run_report(Some(&String::from_utf8_lossy(&out.buf)), &r, s.source_map(), id)
    });
    pack(&json)
}

#[no_mangle]
pub unsafe extern "C" fn repl_eval(src_ptr: *const u8, src_len: usize, flags: u32) -> *mut u8 {
    repl_eval_in(src_ptr, src_len, flags, src_ptr, 0)
}

/// `repl_eval` with stdin: the answers to the line's `اسأل` (one per line). Without enough answers the line stops with X016 and the
/// report says `needsInput`; the page then asks, resets the session, replays what it had run, and sends the line again with one more answer.
#[no_mangle]
pub unsafe extern "C" fn repl_eval_in(src_ptr: *const u8, src_len: usize, flags: u32, in_ptr: *const u8, in_len: usize) -> *mut u8 {
    let src = text(src_ptr, src_len);
    let stdin = text(in_ptr, in_len);
    #[cfg(feature = "lawha")]
    crate::stdlib::lawha::clear();
    let json = SESSION.with(|s| {
        let mut s = s.borrow_mut();
        if flags & 1 != 0 {
            let r = EvalResult { incomplete: s.is_incomplete(&src), ..Default::default() };
            return eval_report(None, &r, s.source_map());
        }
        let mut input = Cursor::new(stdin.into_bytes());
        let mut out = HostOut::default();
        let r = s.eval_line(&src, &mut Io { input: &mut input, out: &mut out });
        eval_report(Some(&String::from_utf8_lossy(&out.buf)), &r, s.source_map())
    });
    pack(&json)
}
