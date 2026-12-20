//! The examples (`مثال ف 2 مع 4 = 3`): `lang0 تحقق` runs each one and says what came out when it is not what was written.
//!
//! Only definitions are loaded (functions, types, enums, the pure libraries and the constants made of plain values); no statement
//! of the program runs, and an example whose code has an effect outside itself (`purity`) is not run. Printing goes nowhere.
//! No solver is needed. A normal run (`lang0 ملف`) never looks at an example.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::ast::*;
use crate::interp::{big_stack, Ctl, Interp};
use crate::purity;
use crate::span::{SourceMap, Span};
use crate::value::{display_quoted, values_eq};
use crate::Io;

/// An example that has not ended after this long stops the whole command (it may be an endless loop).
const LIMIT_SECS: u64 = 30;

#[derive(Clone, Debug, PartialEq)]
pub enum ExampleOutcome {
    Pass,
    /// Ran, and gave another value: (expected, actual) as the program prints them.
    Fail { expected: String, actual: String },
    /// The code raised an error.
    Error(String),
    /// Not run, and why.
    Skipped(String),
}

#[derive(Clone, Debug)]
pub struct ExampleResult {
    pub span: Span,
    /// The call as written (`معدل 2 مع 4`) and the value written after `=`.
    pub call: String,
    pub expected: String,
    pub outcome: ExampleOutcome,
}

impl ExampleResult {
    pub fn ok(&self) -> bool {
        self.outcome == ExampleOutcome::Pass
    }
}

fn text_of(sm: &SourceMap, sp: Span) -> String {
    let t = &sm.get(sp.file).text;
    t.get(sp.start as usize..sp.end as usize).unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A value made of literals and names only: safe to compute when the definitions are loaded.
fn plain(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::BigInt(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Name(_) => true,
        ExprKind::Str(parts) => parts.iter().all(|p| matches!(p, StrPart::Text(_))),
        ExprKind::Unary { expr, .. } => plain(expr),
        ExprKind::Binary { left, right, .. } => plain(left) && plain(right),
        ExprKind::List(xs) => xs.iter().all(plain),
        _ => false,
    }
}

/// Run the examples of `prog`.
pub fn run(prog: &Program, sm: &SourceMap) -> Vec<ExampleResult> {
    let found: Vec<&ExampleDef> = prog.stmts.iter().filter_map(|s| if let StmtKind::Example(e) = &s.kind { Some(e) } else { None }).collect();
    if found.is_empty() {
        return vec![];
    }
    let file = found[0].span.file;
    let (name, text) = (sm.get(file).name.clone(), sm.get(file).text.clone());
    // an example whose code reaches outside itself is not run: the same analysis as `lang0 اختبر`, on a function that returns both values
    let mut probe = prog.clone();
    for (k, ex) in found.iter().enumerate() {
        let both = Expr { kind: ExprKind::List(vec![ex.call.clone(), ex.expected.clone()]), span: ex.span };
        let body = vec![Stmt { kind: StmtKind::Return(Some(both)), span: ex.span }];
        let name = Ident { name: format!("%مثال{k}"), span: ex.span };
        let def = FnDef { public: false, mutating: false, name, params: vec![], ret: None, body, requires: vec![], ensures: vec![], span: ex.span };
        probe.stmts.push(Stmt { kind: StmtKind::Fn(def), span: ex.span });
    }
    let verdicts = purity::analyze(&probe);
    let pure: Vec<bool> = (0..found.len()).map(|k| verdicts.iter().any(|v| !v.method && v.pure && v.name == format!("%مثال{k}"))).collect();

    let work = |stack: usize| -> Vec<ExampleOutcome> {
        let all = |o: ExampleOutcome| vec![o; found.len()];
        let mut sm2 = SourceMap::new();
        let f2 = sm2.add(name.clone(), text.clone());
        let Ok(prog2) = crate::parser::parse(&text, f2) else {
            return all(ExampleOutcome::Skipped("في الملف أخطاء تمنع فحص الأمثلة. أصلح الأخطاء المعروضة أولًا ثم أعد الفحص.".into()));
        };
        let examples: Vec<&ExampleDef> = prog2.stmts.iter().filter_map(|s| if let StmtKind::Example(e) = &s.kind { Some(e) } else { None }).collect();
        let mut input: &[u8] = b"";
        let mut sink = std::io::sink();
        let mut io = Io { input: &mut input, out: &mut sink };
        // SAFETY: the interpreter does not outlive this closure (the same cast as in `interp::run_program_mode`)
        let io: &mut Io<'static> = unsafe { &mut *(&mut io as *mut Io<'_> as *mut Io<'static>) };
        let mut it = Interp::new(&mut sm2, io, f2, stack);
        let defs: Vec<Stmt> = prog2
            .stmts
            .iter()
            .filter(|s| match &s.kind {
                StmtKind::Fn(_) | StmtKind::Type(_) | StmtKind::Enum(_) => true,
                StmtKind::Use { path } => path.len() == 1 && (path[0].name == wn!(mod.math) || path[0].name == wn!(mod.bits)),
                _ => false,
            })
            .cloned()
            .collect();
        let defs: &'static [Stmt] = Box::leak(defs.into_boxed_slice());
        it.enter_main();
        if it.exec_body(defs).is_err() {
            return all(ExampleOutcome::Skipped("لم يستطع الفحص قراءة الدوال والأنواع المعرّفة في الملف.".into()));
        }
        for s in &prog2.stmts {
            if let StmtKind::Bind { mutable: false, name, value, .. } = &s.kind {
                if plain(value) {
                    if let Ok(v) = it.eval(value) {
                        it.bind(&name.name, v, false);
                    }
                }
            }
        }
        examples
            .iter()
            .enumerate()
            .map(|(k, ex)| {
                if !pure[k] {
                    return ExampleOutcome::Skipped("لم يُشغَّل هذا المثال لأن فيه أمرًا يغيّر خارج البرنامج، كالطباعة أو الملفات أو الشبكة. اجعل المثال تعبيرًا يحسب قيمة فقط دون طباعة أو ملفات أو شبكة.".into());
                }
                let fail = |c: Ctl| match c {
                    Ctl::Err(d) if d.code == "X001" => ExampleOutcome::Error(format!("{} (يشغّل المثال التعريفات فقط: الدوال والأنواع والثوابت، دون بقية أسطر الملف)", d.message)),
                    Ctl::Err(d) => ExampleOutcome::Error(format!("{} ({})", d.message, d.code)),
                    Ctl::Ret(_) => ExampleOutcome::Error(format!("توقف تنفيذ المثال قبل أن يصل إلى نتيجة، لأنه وصل إلى «{}». احذف من المثال ما يوقفه، واكتب تعبيرًا بسيطًا ينتهي بقيمة.", w!(kw.return))),
                };
                let actual = match it.eval(&ex.call) {
                    Ok(v) => v,
                    Err(c) => return fail(c),
                };
                let expected = match it.eval(&ex.expected) {
                    Ok(v) => v,
                    Err(c) => return fail(c),
                };
                if values_eq(&actual, &expected) {
                    ExampleOutcome::Pass
                } else {
                    ExampleOutcome::Fail { expected: display_quoted(&expected), actual: display_quoted(&actual) }
                }
            })
            .collect()
    };

    // an endless loop in an example must not hang the command
    let done = Arc::new(AtomicBool::new(false));
    {
        let done = done.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(LIMIT_SECS));
            if !done.load(Ordering::SeqCst) {
                eprintln!("؟ تأخر أحد الأمثلة أكثر من {LIMIT_SECS} ثانية، فقد تكون فيه حلقة لا تنتهي، فتوقف التحقق من الأمثلة. راجع الأمثلة وتأكد أن كل حلقة فيها تنتهي.");
                std::process::exit(1);
            }
        });
    }
    let outcomes = big_stack::run("lang0-examples", &work);
    done.store(true, Ordering::SeqCst);
    let outcomes = outcomes.unwrap_or_else(|| vec![ExampleOutcome::Error("توقف المحرك فجأة قبل أن يكمل عمله. أعد المحاولة، فإن تكرر ذلك فأبلغ عنه مع برنامجك.".into()); found.len()]);
    found
        .iter()
        .zip(outcomes)
        .map(|(ex, outcome)| ExampleResult { span: ex.span, call: text_of(sm, ex.call.span), expected: text_of(sm, ex.expected.span), outcome })
        .collect()
}
