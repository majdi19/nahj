//! Verified programming: `lang0 تحقق ملف.l0` proves the contracts (`يشترط` / `يضمن` /
//! `ثابت الحلقة` / `ينقص`) of the functions with Z3, proves the laws (`قانون`, also in fixed-width numbers) and runs the
//! examples (`مثال`, no solver needed).
//!
//! * `gen`: AST -> proof obligations as SMT-LIB2 text (no Z3 needed, snapshot-testable).
//! * `z3`: runs `z3 -in -smt2` and parses the answer.
//! * this file: drives both and renders the report in Arabic.

pub mod examples;
pub mod gen;
mod names;
pub mod z3;

#[cfg(test)]
mod tests;

use std::path::Path;

use crate::ast::Program;
use crate::span::{SourceMap, Span};
use examples::ExampleResult;
use gen::{FnVcs, Generated, LawInfo, Vc, VcKind};

const TIMEOUT_MS: u32 = 15_000;

#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    Valid,
    /// Counterexample: (Arabic name, value).
    Invalid(Vec<(String, String)>),
    Unknown(String),
    /// Z3 could not be run / printed something unexpected.
    Error(String),
}

#[derive(Clone, Debug)]
pub struct VcResult {
    pub vc: Vc,
    pub verdict: Verdict,
    /// A refuted law's comparison: what its two sides came to at the counterexample, as (source text, value).
    pub sides: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
pub struct FnResult {
    pub name: String,
    pub key: String,
    /// Functions whose `يضمن` this one relied on.
    pub deps: Vec<String>,
    /// A function it relied on that is not proved: then this one is not proved either (its own obligations may all hold).
    pub dep_failed: Option<String>,
    pub span: Span,
    pub ensures: Vec<String>,
    /// It has preconditions: the proof is for the values that satisfy them.
    pub conditional: bool,
    /// Its preconditions can never all hold, so whatever was «proved» about it is empty.
    pub vacuous: bool,
    pub results: Vec<VcResult>,
    pub unsupported: Option<(Span, String)>,
    /// A law (`قانون`): `name` is the function it is about.
    pub law: Option<LawInfo>,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub funcs: Vec<FnResult>,
    /// The examples (`مثال`), run before the proofs.
    pub examples: Vec<ExampleResult>,
    /// The file has statements outside functions: they are not checked, and the report says so.
    pub outside: bool,
}

impl FnResult {
    fn own_ok(&self) -> bool {
        self.unsupported.is_none() && !self.vacuous && self.results.iter().all(|r| r.verdict == Verdict::Valid)
    }
    pub fn ok(&self) -> bool {
        self.own_ok() && self.dep_failed.is_none()
    }
}

impl Report {
    /// Every function with clauses was proven.
    pub fn ok(&self) -> bool {
        self.funcs.iter().all(|f| f.ok()) && self.examples.iter().all(|e| e.ok())
    }
}

/// Generate the obligations (no solver involved).
pub fn generate(prog: &Program, sm: &SourceMap) -> Generated {
    gen::generate(prog, sm)
}

/// Prove everything with the Z3 at `z3`.
pub fn verify_program(prog: &Program, sm: &SourceMap, z3_path: &Path) -> Report {
    let examples = examples::run(prog, sm);
    let g = generate(prog, sm);
    let mut funcs: Vec<FnResult> = g.funcs.iter().map(|f| check_fn(f, &g.decls, z3_path)).collect();
    settle_dependencies(&mut funcs);
    use crate::ast::StmtKind;
    let outside = prog.stmts.iter().any(|s| !matches!(s.kind, StmtKind::Fn(_) | StmtKind::Use { .. } | StmtKind::Type(_) | StmtKind::Enum(_) | StmtKind::Law(_) | StmtKind::Example(_)));
    Report { funcs, examples, outside }
}

/// Does the file need the solver (a function with clauses, or a law)? A file with only examples does not.
pub fn needs_solver(prog: &Program) -> bool {
    use crate::ast::StmtKind;
    prog.stmts.iter().any(|s| match &s.kind {
        StmtKind::Fn(d) => gen::has_spec(d),
        StmtKind::Law(_) => true,
        _ => false,
    })
}

/// A proof is only as good as the guarantees it assumed. Greatest fixpoint: a function stays proved while every function whose
/// `يضمن` it relied on stays proved (so recursion and mutual recursion, proved by induction on the depth of the calls, are fine,
/// and a callee that fails, is unsupported or is itself in doubt takes its callers down with it).
fn settle_dependencies(funcs: &mut [FnResult]) {
    let mut good: Vec<bool> = funcs.iter().map(|f| f.own_ok()).collect();
    loop {
        let mut changed = false;
        for i in 0..funcs.len() {
            if !good[i] {
                continue;
            }
            let bad = funcs[i].deps.iter().find_map(|d| funcs.iter().position(|f| &f.key == d).filter(|&j| !good[j]));
            if let Some(j) = bad {
                good[i] = false;
                funcs[i].dep_failed = Some(funcs[j].name.clone());
                changed = true;
            }
        }
        if !changed {
            return;
        }
    }
}

fn check_fn(f: &FnVcs, decls: &[String], z3_path: &Path) -> FnResult {
    let mut results = vec![];
    for vc in &f.vcs {
        let script = vc.smt(decls);
        let mut sides = vec![];
        let verdict = match z3::run(z3_path, &script, TIMEOUT_MS) {
            Ok(z3::Answer::Unsat) => Verdict::Valid,
            Ok(z3::Answer::Sat(vals)) => {
                // a fixed-width law: Z3 prints `#xffffffff`, the report says the number
                let shown = |smt: &str| vals.iter().find(|(n, _)| n == smt).map(|(_, v)| vc.bv.and_then(|w| w.decode(v)).unwrap_or_else(|| v.clone()));
                let cex = vc.view.iter().filter_map(|(label, smt)| shown(smt).map(|v| (label.clone(), v))).collect();
                sides = vc.sides.iter().flatten().filter_map(|(label, smt)| shown(smt).map(|v| (label.clone(), v))).collect();
                Verdict::Invalid(cex)
            }
            Ok(z3::Answer::Unknown(why)) => Verdict::Unknown(why),
            Err(e) => Verdict::Error(e),
        };
        results.push(VcResult { vc: vc.clone(), verdict, sides });
    }
    // only a definite «never»: a solver that cannot decide does not accuse the preconditions
    let vacuous = f.pre.as_ref().is_some_and(|vc| matches!(z3::run(z3_path, &vc.smt(decls), TIMEOUT_MS), Ok(z3::Answer::Unsat)));
    FnResult { conditional: f.pre.is_some(), vacuous, name: f.name.clone(), key: f.key.clone(), deps: f.deps.clone(), dep_failed: None, span: f.span, ensures: f.ensures.clone(), results, unsupported: f.unsupported.clone(), law: f.law.clone() }
}

// ---------------------------------------------------------------------------
// the Arabic report
// ---------------------------------------------------------------------------

fn where_line(sm: &SourceMap, sp: Span) -> String {
    let (line, col) = sm.line_col(sp.file, sp.start);
    format!("  ← {}، السطر {line}، العمود {col}", sm.get(sp.file).name)
}

fn cex_text(cex: &[(String, String)]) -> String {
    if cex.is_empty() {
        return String::new();
    }
    let parts: Vec<String> = cex.iter().map(|(n, v)| format!("{n} = {v}")).collect();
    format!(" عند: {}", parts.join("، "))
}

/// The sentence of a counterexample: what breaks.
fn broken(vc: &Vc) -> String {
    match vc.kind {
        VcKind::Post => format!("ينكسر الوعد «{}»", vc.text),
        VcKind::CallPre => format!("ينكسر شرط الدالة «{}»: «{}» عند استدعائها", vc.callee.as_deref().unwrap_or("؟"), vc.text),
        VcKind::InvEntry => format!("ينكسر ثابت الحلقة «{}» قبل أول دورة", vc.text),
        VcKind::InvKeep => format!("ينكسر ثابت الحلقة «{}» بعد دورة من الحلقة", vc.text),
        VcKind::MeasureNonNeg => format!("العدد الذي كتبته بعد «{}» «{}» قد يصير أصغر من صفر.", w!(ctx.decreases), vc.text),
        VcKind::MeasureDrop => format!("العدد الذي كتبته بعد «{}» «{}» لا يصغر في إحدى دورات الحلقة، فقد لا تنتهي الحلقة.", w!(ctx.decreases), vc.text),
        VcKind::DivZero => format!("تحدث قسمة على صفر في «{}»", vc.text),
        VcKind::Index => format!("تحدث قراءة خارج القائمة في «{}»", vc.text),
    }
}

/// One Arabic sentence about an obligation, `what` = what it claims (for the ones left undecided).
fn claim(vc: &Vc) -> String {
    match vc.kind {
        VcKind::Post => format!("الضمان «{}»", vc.text),
        VcKind::CallPre => format!("الشرط المسبق «{}» للدالة «{}»", vc.text, vc.callee.as_deref().unwrap_or("؟")),
        VcKind::InvEntry => format!("ثابت الحلقة «{}» عند الدخول للحلقة", vc.text),
        VcKind::InvKeep => format!("ثابت الحلقة «{}» بعد دورة من الحلقة", vc.text),
        VcKind::MeasureNonNeg => format!("مقياس الإنقاص «{}» (يجب أن يكون غير سالب)", vc.text),
        VcKind::MeasureDrop => format!("مقياس الإنقاص «{}» (يجب أن ينقص في كل دورة)", vc.text),
        VcKind::DivZero => format!("المقسوم عليه في «{}» (يجب ألّا يكون صفرًا)", vc.text),
        VcKind::Index => format!("الموقع في «{}» (يجب أن يكون داخل القائمة)", vc.text),
    }
}

fn proven_line(vc: &Vc) -> String {
    match vc.kind {
        VcKind::Post => unreachable!(),
        VcKind::CallPre => format!("  ✓ الشرط المسبق «{}» للدالة «{}» متحقق عند الاستدعاء", vc.text, vc.callee.as_deref().unwrap_or("؟")),
        VcKind::InvEntry => format!("  ✓ ثابت الحلقة «{}» صحيح عند الدخول", vc.text),
        VcKind::InvKeep => format!("  ✓ ثابت الحلقة «{}» يبقى صحيحًا بعد كل دورة", vc.text),
        VcKind::MeasureNonNeg => format!("  ✓ مقياس «{}» لا ينخفض دون الصفر", vc.text),
        VcKind::MeasureDrop => format!("  ✓ مقياس «{}» ينقص في كل دورة (تنتهي الحلقة)", vc.text),
        VcKind::DivZero => format!("  ✓ لا توجد قسمة على صفر في «{}»", vc.text),
        VcKind::Index => format!("  ✓ الموقع في «{}» داخل القائمة دائمًا", vc.text),
    }
}

/// What a «proved» verdict takes for granted (decision pages 01 and 02): the proof is about the mathematics of the written code.
const ASSUMPTIONS: &str = concat!("\nافتراضات البرهان (الدوال المتحقق منها صحيحة بشرط):
  • ينتهي البرنامج بانتهاء الحلقات وتوقّف الاستدعاء الذاتي (البرهان على الصحة الجزئية، إلا إذا كتبت «", w!(ctx.decreases), "»).
  • الأعداد ضمن حد X004. يستعمل البرهان أعدادًا بلا حد، ويتوقّف التشغيل بخطأ X004 إذا تجاوز الناتج مليون بت.
  • حدود الحلقات ضمن i64 (أصغر من 9223372036854775807).
  • المعاملات أعداد صحيحة أو منطقية: النوع مستنتج، فاستدعاء مثل ف(0.5) خارج البرهان. والمعامل الذي تقرأ الدالة عناصره بـ«", w!(fn.item), "» أو تمر عليه بـ«", w!(kw.for), "» أو تقارنه بقائمة مكتوبة هو قائمة أعداد صحيحة.
  • البرهان لا يشمل أردوينو (Arduino)، فأعداده من 32 بت وتلتف دون تنبيه.
");

/// The examples, one line each; (text, passed, failed).
pub fn render_examples(examples: &[ExampleResult], sm: &SourceMap) -> (String, usize, usize) {
    use examples::ExampleOutcome as O;
    let (mut out, mut pass, mut fail) = (String::new(), 0, 0);
    for e in examples {
        match &e.outcome {
            O::Pass => {
                pass += 1;
                out.push_str(&format!("✓ {} {} = {}\n", w!(ctx.example), e.call, e.expected));
                continue;
            }
            O::Fail { expected, actual } => out.push_str(&format!("✗ {} {}: المتوقع {expected}، لكن الناتج {actual}\n", w!(ctx.example), e.call)),
            O::Error(m) => out.push_str(&format!("✗ {} {}: حدث خطأ وقت التشغيل: {m}\n", w!(ctx.example), e.call)),
            O::Skipped(why) => out.push_str(&format!("؟ {} {}: لم يُشغَّل: {why}\n", w!(ctx.example), e.call)),
        }
        fail += 1;
        out.push_str(&where_line(sm, e.span));
        out.push('\n');
    }
    (out, pass, fail)
}

fn law_head(f: &FnResult) -> String {
    match &f.law {
        Some(l) if !l.width_text.is_empty() => format!("{} {} {} {}", w!(ctx.law), f.name, w!(kw.on), l.width_text),
        _ => format!("{} {}", w!(ctx.law), f.name),
    }
}

/// One law: true = proved, false = not (and it said why).
fn render_law(f: &FnResult, sm: &SourceMap, out: &mut String) -> bool {
    let head = law_head(f);
    if let Some((sp, msg)) = &f.unsupported {
        out.push_str(&format!("؟ تعذّر التحقق من {head}: غير مدعوم. السبب: {msg}\n{}\n", where_line(sm, *sp)));
        return false;
    }
    if let (true, Some(dep)) = (f.own_ok(), &f.dep_failed) {
        out.push_str(&format!("؟ تعذّر التحقق من {head}: يعتمد على ضمان الدالة «{dep}»، وهي غير متحقّق منها\n{}\n", where_line(sm, f.span)));
        return false;
    }
    if f.vacuous {
        out.push_str(&format!("✗ {head}: الشروط تناقض بعضها، فلا توجد قيم تحققها كلها معًا، ولذلك لا معنى للبرهان.\n{}\n", where_line(sm, f.span)));
        return false;
    }
    let failed: Vec<&VcResult> = f.results.iter().filter(|r| r.verdict != Verdict::Valid).collect();
    if failed.is_empty() {
        let posts: Vec<String> = f.ensures.iter().map(|e| format!("«{e}»")).collect();
        let all = if f.conditional { "مبرهن لكل المدخلات التي تحقق الشروط" } else { "مبرهن لكل المدخلات" };
        out.push_str(&format!("✓ {head} {all}: {}\n", posts.join(concat!(" ", w!(kw.and), " "))));
        return true;
    }
    for r in failed {
        match &r.verdict {
            Verdict::Invalid(cex) => {
                out.push_str(&format!("✗ {head}: {}\n", broken(&r.vc)));
                if !cex.is_empty() {
                    out.push_str(&format!("    {}\n", cex_text(cex).trim_start()));
                }
                if let [(lt, lv), (rt, rv)] = r.sides.as_slice() {
                    out.push_str(&format!("    قيمة «{lt}» = {lv}، وقيمة «{rt}» = {rv}\n"));
                }
            }
            Verdict::Unknown(_) => out.push_str(&format!("؟ {head}: لم نستطع حسم {}، فقد انتهى الوقت أو كانت المسألة صعبة جدًا.\n", claim(&r.vc))),
            Verdict::Error(e) => out.push_str(&format!("؟ {head}: تعذّر على المُحقق فحص {} بسبب مشكلة داخلية: {e}\n", claim(&r.vc))),
            Verdict::Valid => unreachable!(),
        }
        out.push_str(&where_line(sm, r.vc.at));
        out.push('\n');
    }
    false
}

/// Render the whole report (Arabic).
pub fn render(report: &Report, sm: &SourceMap) -> String {
    let mut out = String::new();
    let (mut good, mut bad, mut law_good, mut law_bad, mut width_law) = (0, 0, 0, 0, false);
    let (text, ex_pass, ex_fail) = render_examples(&report.examples, sm);
    out.push_str(&text);
    for f in &report.funcs {
        if let Some(l) = &f.law {
            if render_law(f, sm, &mut out) {
                law_good += 1;
                width_law |= l.width.is_some();
            } else {
                law_bad += 1;
            }
            continue;
        }
        if let Some((sp, msg)) = &f.unsupported {
            bad += 1;
            out.push_str(&format!("؟ تعذّر التحقق من الدالة «{}»: {msg}\n{}\n", f.name, where_line(sm, *sp)));
            continue;
        }
        if let (true, Some(dep)) = (f.own_ok(), &f.dep_failed) {
            bad += 1;
            out.push_str(&format!(
                "؟ تعذّر التحقق من الدالة «{}»: تعتمد على ضمان الدالة «{dep}»، وهي غير متحقّق منها
{}
",
                f.name,
                where_line(sm, f.span)
            ));
            continue;
        }
        if f.vacuous {
            bad += 1;
            out.push_str(&format!(
                "✗ الدالة {}: الشروط تناقض بعضها، فلا توجد قيم تحققها كلها معًا، ولذلك لا معنى للبرهان.\n{}\n",
                f.name,
                where_line(sm, f.span)
            ));
            continue;
        }
        let failed: Vec<&VcResult> = f.results.iter().filter(|r| r.verdict != Verdict::Valid).collect();
        if failed.is_empty() {
            good += 1;
            let posts: Vec<String> = f.ensures.iter().map(|e| format!("«{e}»")).collect();
            let all = if f.conditional { "مُثبتة لكل الأعداد الصحيحة التي تحقق شروطها" } else { "مُثبتة لكل الأعداد الصحيحة" };
            if posts.is_empty() {
                out.push_str(&format!("✓ تحقق: الدالة {} {all} (كل الشروط التي كتبتها فيها)\n", f.name));
            } else {
                out.push_str(&format!("✓ تحقق: الدالة {} {all}: {}\n", f.name, posts.join(concat!(" ", w!(kw.and)))));
            }
            for r in f.results.iter().filter(|r| r.vc.kind != VcKind::Post) {
                out.push_str(&proven_line(&r.vc));
                out.push('\n');
            }
            continue;
        }
        bad += 1;
        for r in failed {
            let what = claim(&r.vc);
            match &r.verdict {
                Verdict::Invalid(cex) => out.push_str(&format!("✗ الدالة {}: {}{}\n", f.name, broken(&r.vc), cex_text(cex))),
                Verdict::Unknown(_) => out.push_str(&format!("؟ الدالة {}: لم نستطع حسم {what}، فقد انتهى الوقت أو كانت المسألة صعبة جدًا.\n", f.name)),
                Verdict::Error(e) => out.push_str(&format!("؟ الدالة {}: تعذّر على المُحقق فحص {what} بسبب مشكلة داخلية: {e}\n", f.name)),
                Verdict::Valid => unreachable!(),
            }
            out.push_str(&where_line(sm, r.vc.at));
            out.push('\n');
        }
    }
    if report.funcs.is_empty() && report.examples.is_empty() {
        out.push_str(concat!("لا توجد دوال لها شروط تحقق (", w!(ctx.requires), " / ", w!(ctx.ensures), " / ", w!(kw.const), " ", w!(ctx.loop), ") ولا قوانين ولا أمثلة.\n"));
    } else {
        if good + law_good > 0 {
            out.push_str(ASSUMPTIONS);
        }
        if width_law {
            out.push_str(concat!("  • القانون ذو العرض الثابت (", w!(kw.on), " ط32 مثلًا): يلتف ناتج الجمع والطرح والضرب والقسمة عند حد العرض كما في «", w!(lib.bits.wrap), "»، فالبرهان يخص أعداد هذا العرض، لا الأعداد غير المحدودة.\n"));
        }
        let outside = if report.outside { " يفحص «تحقق» الدوال والقوانين والأمثلة فقط، دون الأسطر خارجها (مثل استدعاء الدوال)." } else { "" };
        let mut parts = vec![];
        if good + bad > 0 || (law_good + law_bad == 0 && report.examples.is_empty()) {
            parts.push(format!("دوال متحقق منها: {good}، دوال بها مشكلات: {bad}"));
        }
        if law_good + law_bad > 0 {
            parts.push(format!("قوانين مبرهنة: {law_good}، قوانين بها مشكلات: {law_bad}"));
        }
        if !report.examples.is_empty() {
            parts.push(format!("أمثلة ناجحة: {ex_pass}، أمثلة فاشلة: {ex_fail}"));
        }
        out.push_str(&format!("\nالخلاصة: {}.{outside}\n", parts.join("؛ ")));
    }
    out
}
