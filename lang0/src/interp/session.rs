//! Persistent top-level state for a REPL session (see `crate::repl`): the globals, the user enums and the
//! random state survive between two `exec_session` calls. The program that opens a session runs on the VM when it can (`vm`);
//! its names then move to the tree interpreter (`vm::run` with `keep`), which runs every line typed afterwards.

use super::*;

pub struct SessionState {
    pub globals: Globals,
    variants: Option<crate::smap::SMap<Vec<(Rc<EnumInfo>, usize)>>>,
    rng: u64,
}

impl SessionState {
    pub fn new() -> SessionState {
        SessionState { globals: new_globals(), variants: None, rng: 0 }
    }
}

impl Default for SessionState {
    fn default() -> Self {
        Self::new()
    }
}

/// What one `exec_session` call produced (all `Send`, so it can cross the interpreter thread).
pub struct Outcome {
    /// `Some` only for a final expression statement with a non-unit value (when `want_value`).
    pub value_display: Option<String>,
    /// the last statement defined something (`ليكن`، `ثابت`، `عرّف`، `نوع`، `تعداد`، `استخدم`)
    pub is_definition: bool,
}

fn run_in(st: &mut SessionState, prog: &Program, it: &mut Interp<'_>, file: FileId, want_value: bool, vm: bool) -> Result<Outcome, Diagnostic> {
    if let Some(v) = st.variants.take() {
        it.variants = v;
    }
    it.rng = st.rng;
    if vm {
        if let Some(compiled) = it.compile_for_vm(prog, file, true) {
            st.globals = it.frame().globals.clone();
            let r = crate::vm::vm::run(it, compiled, true);
            st.variants = Some(std::mem::take(&mut it.variants));
            st.rng = it.rng;
            return r.map(|()| Outcome { value_display: None, is_definition: false });
        }
    }
    it.set_main_dir(file);
    it.frames.push(Frame::new(st.globals.clone(), false, Rc::new(Vec::new())));
    let n = prog.stmts.len();
    let is_definition = matches!(
        prog.stmts.last().map(|s| &s.kind),
        Some(StmtKind::Bind { .. } | StmtKind::Fn(_) | StmtKind::Type(_) | StmtKind::Enum(_) | StmtKind::Use { .. })
    );
    let (head, last) = match prog.stmts.last().map(|s| &s.kind) {
        Some(StmtKind::Expr(e)) if want_value => (&prog.stmts[..n - 1], Some(e)),
        _ => (&prog.stmts[..], None),
    };
    let mut shown = None;
    let mut res: Result<(), Diagnostic> = match it.exec_body(head) {
        Ok(()) | Err(Ctl::Ret(_)) => Ok(()),
        Err(Ctl::Err(d)) => Err(*d),
    };
    if res.is_ok() {
        if let Some(e) = last {
            match it.eval(e) {
                Ok(Value::Unit) => {}
                Ok(v) => shown = Some(display_quoted(&v)),
                Err(Ctl::Err(d)) => res = Err(*d),
                Err(Ctl::Ret(_)) => {}
            }
        }
    }
    st.variants = Some(std::mem::take(&mut it.variants));
    st.rng = it.rng;
    res.map(|()| Outcome { value_display: shown, is_definition })
}

#[cfg(target_arch = "wasm32")]
pub fn exec_session(st: &mut SessionState, prog: &Program, sm: &mut SourceMap, file: FileId, io: &mut Io, want_value: bool, vm: bool) -> Result<Outcome, Diagnostic> {
    let io: &mut Io<'static> = unsafe { &mut *(io as *mut Io<'_> as *mut Io<'static>) };
    let mut it = Interp::new(sm, io, file, WASM_STACK_SIZE);
    run_in(st, prog, &mut it, file, want_value, vm)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn exec_session(st: &mut SessionState, prog: &Program, sm: &mut SourceMap, file: FileId, io: &mut Io, want_value: bool, vm: bool) -> Result<Outcome, Diagnostic> {
    let sm_p = SendPtr(sm as *mut SourceMap);
    let io_p = SendPtr(io as *mut Io<'_> as *mut Io<'static>);
    let st_p = SendPtr(st as *mut SessionState);
    #[cfg(live)]
    let live = crate::live::settings();
    let work = move |size: usize| {
        #[cfg(live)]
        crate::live::carry(live);
        // SAFETY: the pointers outlive the worker's use of them (see `big_stack::run`) and are only used from it.
        let sm: &mut SourceMap = unsafe { &mut *sm_p.get() };
        let io: &mut Io<'static> = unsafe { &mut *io_p.get() };
        let st: &mut SessionState = unsafe { &mut *st_p.get() };
        let mut it = Interp::new(sm, io, file, size);
        run_in(st, prog, &mut it, file, want_value, vm)
    };
    if let Some(r) = big_stack::run("lang0-session", &work) {
        return r;
    }
    Err(Diagnostic::error("X000", Span::new(file, 0, 0), "حدث عطل داخلي في المفسّر وتعذّر المتابعة.")
        .with_help("العطل في المفسّر. حاول تبسيط البرنامج وأبلغنا عنه."))
}
