//! The interpreter's worker thread: a big stack, and an internal panic there becomes `None` (the caller reports X000).
//!
//! It works in both panic modes:
//!   - unwind (tests, and `lang0-python`, whose bridge needs `catch_unwind`): the guard's drop reports the panic;
//!   - abort (the shipped `lang0`: smaller): the panic hook reports it and parks the worker for good, so the caller carries on
//!     normally (flushes the output, prints X000 or the JSON report, keeps the session alive) and the process ends as usual.

use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};
use std::thread::{self, Thread};

use super::{SendPtr, STACK_SIZES};

const RUNNING: u8 = 0;
const DONE: u8 = 1;
const PANICKED: u8 = 2;

#[cfg_attr(not(panic = "abort"), allow(dead_code))]
#[derive(Clone, Copy)]
struct Signal {
    state: *const AtomicU8,
    caller: *const Thread,
}

impl Signal {
    /// After this call the worker must not touch anything of the caller's: `state` and `caller` live on its stack.
    fn send(self, v: u8) {
        unsafe {
            let caller = (*self.caller).clone();
            (*self.state).store(v, Ordering::Release);
            caller.unpark();
        }
    }
}

thread_local! {
    static SIGNAL: Cell<Option<Signal>> = const { Cell::new(None) };
}

/// Abort builds: what a panic does instead of killing the process on the spot. No effect in unwind builds.
pub fn install_hook() {
    #[cfg(panic = "abort")]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let default = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                default(info);
                match SIGNAL.try_with(|s| s.take()).ok().flatten() {
                    Some(s) => {
                        s.send(PANICKED);
                        loop {
                            thread::park();
                        }
                    }
                    None => std::process::exit(101),
                }
            }));
        });
    }
}

struct Guard(Signal, bool);
impl Drop for Guard {
    fn drop(&mut self) {
        SIGNAL.with(|s| s.set(None));
        self.0.send(if self.1 { DONE } else { PANICKED });
    }
}

/// Runs `work(stack size)` on a worker thread with the biggest stack the system gives. `None`: it panicked, or no thread at all.
pub(crate) fn run<R>(name: &str, work: &dyn Fn(usize) -> R) -> Option<R> {
    install_hook();
    for size in STACK_SIZES {
        let state = AtomicU8::new(RUNNING);
        let caller = thread::current();
        let mut out: Option<R> = None;
        let mut signal = Signal { state: &state, caller: &caller };
        let sig = SendPtr(&mut signal as *mut Signal);
        let out_p = SendPtr(&mut out as *mut Option<R>);
        let mut work = work;
        let work_p = SendPtr(&mut work as *mut &dyn Fn(usize) -> R);
        let body = move || {
            // SAFETY: the caller does not return before `state` changes, and the worker touches nothing of the caller's after that.
            let sig = unsafe { *sig.get() };
            SIGNAL.with(|s| s.set(Some(sig)));
            let mut g = Guard(sig, false);
            unsafe { *out_p.get() = Some((*work_p.get())(size)) };
            g.1 = true;
        };
        // SAFETY: as above (a scoped thread cannot be used: its scope would wait forever for a parked worker).
        match unsafe { thread::Builder::new().name(name.into()).stack_size(size).spawn_unchecked(body) } {
            Ok(h) => {
                while state.load(Ordering::Acquire) == RUNNING {
                    thread::park();
                }
                if state.load(Ordering::Acquire) == DONE {
                    let _ = h.join(); // the worker's thread-locals are gone before the next run
                    return out;
                }
                return None;
            }
            Err(_) => continue,
        }
    }
    None
}
