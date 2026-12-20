//! Command-line tool. Subcommands accept Arabic and Latin spellings.

mod bridge;

use std::alloc::{GlobalAlloc, Layout, System};
use std::io::{self, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::process::ExitCode;

use lang0::config;
use lang0::diag;
use lang0::repl_cli::StdinInput;
use lang0::span::{FileId, SourceMap};
use lang0::Io;

/// The counting allocator of `--ذاكرة` / `--تقرير` (page 09): it only counts, it never refuses. One thread allocates at a time
/// (the caller waits while the interpreter's worker runs), so plain load + store is enough and costs what a `Cell` would.
/// `inline(never)`: with fat LTO the counting code would otherwise be copied into every allocation site (+75 KB).
struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

#[inline(always)]
fn count(old: usize, new: usize) {
    let v = LIVE.load(Relaxed).wrapping_sub(old).wrapping_add(new);
    LIVE.store(v, Relaxed);
    if new > old && v > PEAK.load(Relaxed) && v < usize::MAX / 2 {
        PEAK.store(v, Relaxed);
    }
}

unsafe impl GlobalAlloc for Counting {
    #[inline(never)]
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = System.alloc(l);
        if !p.is_null() {
            count(0, l.size());
        }
        p
    }
    #[inline(never)]
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = System.alloc_zeroed(l);
        if !p.is_null() {
            count(0, l.size());
        }
        p
    }
    #[inline(never)]
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        count(l.size(), 0);
        System.dealloc(p, l)
    }
    #[inline(never)]
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        let q = System.realloc(p, l, new);
        if !q.is_null() {
            count(l.size(), new);
        }
        q
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

fn live_bytes() -> usize {
    let v = LIVE.load(Relaxed);
    if v > usize::MAX / 2 { 0 } else { v }
}

/// `64م`, `64000ك`, `1ج`, or plain bytes (1ك = 1024). Zero, a fraction, a sign or an unknown unit: None.
fn parse_limit(s: &str) -> Option<usize> {
    let s = lang0::stdlib::latin_digits(s.trim());
    let digits = s.chars().take_while(|c| c.is_ascii_digit()).count();
    let shift = match &s[digits..] {
        "" => 0,
        "ك" | "k" | "K" => 10,
        "م" | "m" | "M" => 20,
        "ج" | "g" | "G" => 30,
        _ => return None,
    };
    s[..digits].parse::<usize>().ok().filter(|n| *n > 0)?.checked_mul(1 << shift)
}

/// `--تقرير`: one line on stderr after the run (also when the program failed).
fn memory_report(start: std::time::Instant) {
    let mb = |b: usize| format!("{:.2}", b as f64 / 1048576.0);
    eprintln!(
        "تقرير التشغيل: أعلى ذاكرة {} م.ب، الذاكرة المتبقية {} م.ب، الزمن {} م.ث، المحرك: {}",
        mb(PEAK.load(Relaxed)),
        mb(lang0::stdlib::mem::end_live()),
        start.elapsed().as_millis(),
        if lang0::vm::last_native() { "الآلة (VM)" } else { "المفسّر الشجري" }
    );
}

fn usage() -> String {
    format!(
        "{name} {ver}\n\nالاستعمال:\n  {bin} <ملف.{ext}>            شغّل برنامجًا\n  {bin} شغل <ملف.{ext}>        شغّل برنامجًا\n  {bin} افحص <ملف.{ext}>       افحص الشفرة دون تشغيل\n  {bin} ابنِ <ملف.{ext}> [-o اسم.exe]   ملف تنفيذي واحد يشغّل البرنامج دون تثبيت (build)\n  {bin} تحقق <ملف.{ext}>       أثبت شروط الدوال ({ctx_requires}/{ctx_ensures}/{kw_const} {ctx_loop}) بـZ3  [أداة]
  {bin} اختبر <ملف.{ext}> [--مهلة 2] [--بذرة 1]  جرّب شروط الدوال ({ctx_requires}/{ctx_ensures}) بمدخلات مولّدة، واطبع أصغر حالة إخفاق  [أداة]
  {bin} --جيسون [--اسم الاسم] <ملف.{ext}>  شغّل وأعطِ التشخيص كـJSON بسطر على stderr
  {bin} --صدى <ملف.{ext}>             «{fn_ask}» تطبع الجواب بعد السؤال (تظهر المحادثة)
  {bin} --ذاكرة 64م <ملف.{ext}>        حد الذاكرة (ك/م/ج) يوقف البرنامج بخطأ X029 عند تجاوزه
  {bin} --تقرير <ملف.{ext}>            بعد التشغيل: أعلى ذاكرة، الذاكرة المتبقية، الزمن، المحرك (على stderr)
  {bin} {fast} <ملف.{ext}>            مسار سريع اختياري: يترجم إلى رست ثم ينفّذ (يحتاج rustc، ويرجع للمحرك العادي إن تعذّر؛ {explain} يشرح السبب)
  {bin} حوّل <ملف.{ext}> --إلى بايثون [--مسابقة] [--صارم]   حوّل إلى بايثون 3.10+ (convert --to python)  [أداة]
  {bin} نسّق <ملف.{ext}> [--فحص] [--أسلوب مختصر|مسرود]   وحّد تنسيق الملف (يعيد كتابة الملف. يطبع --فحص دون كتابة. يغيّر --أسلوب الصياغة إلى المختصر أو المسرود)  [أداة]
  {bin} نسّق <ملف.{ext}> --ترقية   لملف كُتب لنهج 0.1: أضف الأقواس التي تحفظ معناه في نهج 0.2  [أداة]
  {bin} أردوينو <ملف.{ext}> --لوحة إسب32   ولّد مشروع PlatformIO  [أداة]\n  {bin} جلسة                  جلسة تفاعلية (REPL): اكتب تعبيرًا لترى قيمته
  {bin} نسخة                  اعرض رقم النسخة\n\n[أداة] تتطلب بناءً بميزة tools (أو نسخة المحرر الكاملة).\n",
        name = config::LANG_NAME_AR,
        ver = config::VERSION,
        bin = config::LANG_NAME_LATIN,
        fast = config::FAST_FLAGS[0], explain = config::FAST_EXPLAIN_FLAGS[0],
        ext = config::FILE_EXT, ctx_requires = lang0::w!(ctx.requires), ctx_ensures = lang0::w!(ctx.ensures), kw_const = lang0::w!(kw.const), ctx_loop = lang0::w!(ctx.loop), fn_ask = lang0::w!(fn.ask))
}

/// The tool subcommands exist in every build, but in the light (core) build they only explain how to get them.
#[allow(dead_code)]
fn missing_tool(feature: &str) -> ExitCode {
    eprintln!(
        "هذه الأداة غير متاحة في النسخة الخفيفة. استعمل نسخة الأدوات بالأمر cargo build --release --features tools (أو --features {feature} للأداة وحدها)."
    );
    ExitCode::from(2)
}

/// A program named without its extension (`lang0 شغل برنامج`): the file as written wins, then `.nahj`, `.نهج`, `.noon`, `.نون`, `.l0` beside it.
fn with_ext(path: String) -> String {
    let p = std::path::Path::new(&path);
    if p.exists() || p.extension().is_some() {
        return path;
    }
    config::all_exts().map(|e| format!("{path}.{e}")).find(|f| std::path::Path::new(f).is_file()).unwrap_or(path)
}

fn load(path: &str) -> Result<(SourceMap, FileId), String> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        let why = match e.kind() {
            std::io::ErrorKind::NotFound => "الملف غير موجود.".to_string(),
            std::io::ErrorKind::PermissionDenied => "لا تملك صلاحية فتح الملف، أو أن المسار مجلد وليس ملفًا.".to_string(),
            std::io::ErrorKind::InvalidData => {
                "الترميز ليس UTF-8. أعد الحفظ بترميز UTF-8 (في المفكرة، ملف ← حفظ باسم ← الترميز: UTF-8).".to_string()
            }
            _ => e.to_string(),
        };
        format!("تعذّر فتح الملف «{path}»: {why}")
    })?;
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(&text).to_string();
    let mut sm = SourceMap::new();
    let id = sm.add(path, text);
    Ok((sm, id))
}

/// Remove `--flag value` (any of `names`) from `args` and return the value.
fn take_flag(args: &mut Vec<String>, names: &[&str]) -> Option<Option<String>> {
    let i = args.iter().position(|a| names.contains(&a.as_str()))?;
    args.remove(i);
    if i < args.len() && !args[i].starts_with("--") {
        Some(Some(args.remove(i)))
    } else {
        Some(None)
    }
}

#[cfg(feature = "codegen-arduino")]
/// `lang0 أردوينو ملف.l0 --لوحة esp32 [--مخرج مجلد] [--ابنِ]`
fn arduino_cmd(mut args: Vec<String>) -> ExitCode {
    use lang0::codegen::arduino as ard;
    let board_name = take_flag(&mut args, &["--لوحة", "--board"]).flatten();
    let out_dir = take_flag(&mut args, &["--مخرج", "--out"]).flatten();
    let build = take_flag(&mut args, &["--ابنِ", "--ابن", "--build"]).is_some();
    let size = match args.iter().position(|a| a == "--حجم" || a == "--size") {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    };
    let Some(path) = args.get(1).cloned().map(with_ext) else {
        eprint!("{}", usage());
        return ExitCode::from(2);
    };
    let board = match board_name.as_deref() {
        None => &ard::ESP32,
        Some(n) => match ard::board_by_name(n) {
            Some(b) => b,
            None => {
                eprintln!("لوحة غير معروفة «{n}». المتاح: esp32 (إسب32)، uno_r4 (أونو_ر4)");
                return ExitCode::from(2);
            }
        },
    };
    let (sm, id) = match load(&path) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    let cpp = match ard::transpile_source(&sm.get(id).text, id, board) {
        Ok(c) => c,
        Err(diags) => {
            eprint!("{}", diag::render(&diags, &sm));
            return ExitCode::from(1);
        }
    };
    let stem = std::path::Path::new(&path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "برنامج".into());
    let dir = std::path::PathBuf::from(out_dir.unwrap_or_else(|| format!("أردوينو-{stem}-{}", board.name)));
    if let Err(e) = ard::write_project(&dir, board, &cpp) {
        eprintln!("تعذّرت كتابة الملفات في «{}»: {e}", dir.display());
        return ExitCode::from(1);
    }
    println!("كتبت مشروع PlatformIO ({}) بـ «{}»", board.pio_board, dir.display());
    let pio = std::env::var("PIO").unwrap_or_else(|_| "pio".into());
    if size {
        // `--حجم`: the numbers of the build tool itself, or a plain «not here»; never an estimate
        return match std::process::Command::new(&pio).args(["run", "-j", "3", "-d"]).arg(&dir).output() {
            Ok(o) => {
                let text = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
                let lines: Vec<&str> = text.lines().filter(|l| l.starts_with("RAM:") || l.starts_with("Flash:")).collect();
                if !o.status.success() || lines.is_empty() {
                    eprintln!("لم يكتمل البناء، فلا تتوفر بيانات الحجم. شغّل «{pio} run -d {}» لمعرفة السبب.", dir.display());
                    return ExitCode::from(1);
                }
                println!("الحجم على اللوحة (من أداة البناء):");
                lines.iter().for_each(|l| println!("  {l}"));
                ExitCode::SUCCESS
            }
            Err(_) => {
                println!("أدوات البناء (PlatformIO) غير متاحة على هذا الجهاز، فلا يمكن قياس حجم البرنامج على اللوحة. ثبّتها أو ضع مسارها في متغير البيئة PIO.");
                ExitCode::SUCCESS
            }
        };
    }
    if !build {
        return ExitCode::SUCCESS;
    }
    println!("أبني: {pio} run -j 3 ...");
    match std::process::Command::new(&pio).args(["run", "-j", "3", "-d"]).arg(&dir).status() {
        Ok(s) if s.success() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::from(1),
        Err(e) => {
            eprintln!("تعذّر تشغيل «{pio}»: {e} (ضع مسار pio في متغير البيئة PIO)");
            ExitCode::from(1)
        }
    }
}

#[cfg(feature = "codegen-python")]
/// `lang0 حوّل ملف.l0 --إلى بايثون [--مسابقة] [--صارم] [--مخرج ملف.py]`  (also `convert --to python`)
fn convert_cmd(mut args: Vec<String>) -> ExitCode {
    use lang0::codegen::python as py;
    let target = take_flag(&mut args, &["--إلى", "--الى", "--to"]).flatten().unwrap_or_else(|| "بايثون".into());
    let contest = take_flag(&mut args, &["--مسابقة", "--contest"]).is_some();
    let strict = take_flag(&mut args, &["--صارم", "--strict"]).is_some();
    let out_file = take_flag(&mut args, &["--مخرج", "--out"]).flatten();
    if !matches!(lang0::lexer::normalize_ident(&target).as_str(), "بايثون" | "python" | "py") {
        eprintln!("الهدف «{target}» غير مدعوم. المتاح: بايثون (python).");
        return ExitCode::from(2);
    }
    let Some(path) = args.get(1).cloned().map(with_ext) else {
        eprint!("{}", usage());
        return ExitCode::from(2);
    };
    let (sm, id) = match load(&path) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    match py::transpile_source(&sm.get(id).text, id, py::Options { contest, strict }) {
        Ok(code) => match out_file {
            Some(f) => match std::fs::write(&f, code) {
                Ok(()) => {
                    println!("كتبت «{f}»");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("تعذّرت كتابة «{f}»: {e}");
                    ExitCode::from(1)
                }
            },
            None => {
                let _ = io::stdout().write_all(code.as_bytes());
                ExitCode::SUCCESS
            }
        },
        Err(diags) => {
            eprint!("{}", diag::render(&diags, &sm));
            ExitCode::from(1)
        }
    }
}

#[cfg(feature = "fmt")]
/// `lang0 نسّق ملف.l0 [--فحص]`: rewrite the file in its canonical form (`--فحص`: print instead of writing).
fn fmt_cmd(mut args: Vec<String>) -> ExitCode {
    let dry = take_flag(&mut args, &["--فحص", "--stdout", "--check"]).is_some();
    // `--ترقية`: only the parentheses the 0.2 binding rule needs (it takes no value: the file may follow it)
    let upgrade = args.iter().position(|a| matches!(a.as_str(), "--ترقية" | "--upgrade")).map(|i| args.remove(i)).is_some();
    // `--أسلوب عادي|نحوي`: the optional grammar pieces to and from the ordinary code they stand for
    let mut grammar = None;
    let style = match take_flag(&mut args, &["--أسلوب", "--style"]) {
        None => lang0::fmt::Style::Keep,
        Some(Some(s)) if matches!(s.as_str(), "عادي" | "plain") => {
            grammar = Some(false);
            lang0::fmt::Style::Keep
        }
        Some(Some(s)) if matches!(s.as_str(), "نحوي" | "grammar") => {
            grammar = Some(true);
            lang0::fmt::Style::Keep
        }
        Some(Some(s)) if matches!(s.as_str(), "مختصر" | "short") => lang0::fmt::Style::Short,
        Some(Some(s)) if matches!(s.as_str(), "مسرود" | "prose") => lang0::fmt::Style::Prose,
        Some(_) => {
            eprintln!("يتطلب --أسلوب «مختصر» أو «مسرود».");
            return ExitCode::from(2);
        }
    };
    let Some(path) = args.get(1).cloned().map(with_ext) else {
        eprint!("{}", usage());
        return ExitCode::from(2);
    };
    let (sm, id) = match load(&path) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    let old = sm.get(id).text.clone();
    let formatted = match grammar {
        _ if upgrade => lang0::fmt::upgrade(&old),
        Some(g) => lang0::nahw_fmt::convert(&old, g),
        None => lang0::fmt::format_with(&old, style),
    };
    match formatted {
        Ok(new) if dry => {
            let _ = io::stdout().write_all(new.as_bytes());
            ExitCode::SUCCESS
        }
        Ok(new) => {
            if new == old {
                println!("{}", if upgrade { "لا يحتاج الملف إلى ترقية." } else { "الملف منسّق أصلًا." });
                return ExitCode::SUCCESS;
            }
            match std::fs::write(&path, new) {
                Ok(()) => {
                    println!("{} «{path}».", if upgrade { "رقّيت" } else { "نسّقت" });
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("تعذّرت كتابة «{path}»: {e}");
                    ExitCode::from(1)
                }
            }
        }
        Err(d) => {
            eprint!("{}", diag::render(&d, &sm));
            ExitCode::from(1)
        }
    }
}

#[cfg(not(feature = "codegen-arduino"))]
fn arduino_cmd(_args: Vec<String>) -> ExitCode {
    missing_tool("codegen-arduino")
}
#[cfg(not(feature = "codegen-python"))]
fn convert_cmd(_args: Vec<String>) -> ExitCode {
    missing_tool("codegen-python")
}
#[cfg(not(feature = "fmt"))]
fn fmt_cmd(_args: Vec<String>) -> ExitCode {
    missing_tool("fmt")
}

#[cfg(feature = "verify")]
fn verify_cmd(sm: &SourceMap, id: FileId) -> ExitCode {
    let Some(z3) = lang0::verify::z3::find() else {
        // the examples need no solver: they run, and only the proofs are missed
        let (examples, needs) = match lang0::check_examples_source(sm, id) {
            Ok(x) => x,
            Err(diags) => {
                eprint!("{}", diag::render(&diags, sm));
                return ExitCode::from(1);
            }
        };
        let (text, pass, fail) = lang0::verify::render_examples(&examples, sm);
        print!("{text}");
        if !examples.is_empty() {
            println!("\nالخلاصة: أمثلة ناجحة: {pass}، أمثلة فاشلة: {fail}.");
        }
        if !needs {
            if examples.is_empty() {
                println!("لا توجد شروط ولا قوانين ولا أمثلة.");
            }
            return if fail == 0 { ExitCode::SUCCESS } else { ExitCode::from(1) };
        }
        eprintln!(
            "لم يُعثر على Z3 لإجراء البرهان (أوامر نهج الأخرى لا تتطلبه).
لتفعيل البرهان اختر إجراءً واحدًا مما يلي.
  1) ضع z3.exe وملفاته بجوار lang0.exe، أو في مجلد z3 بجواره.
  2) أو ضع مسار z3.exe الكامل في متغير البيئة NAHJ_Z3.
  3) أو أضف مجلد z3 إلى PATH.
Z3 مجاني: https://github.com/Z3Prover/z3/releases"
        );
        return ExitCode::from(2);
    };
    match lang0::verify_source(sm, id, &z3) {
        Ok(report) => {
            print!("{}", lang0::verify::render(&report, sm));
            if report.ok() { ExitCode::SUCCESS } else { ExitCode::from(1) }
        }
        Err(diags) => {
            eprint!("{}", diag::render(&diags, sm));
            ExitCode::from(1)
        }
    }
}
#[cfg(not(feature = "verify"))]
fn verify_cmd(_sm: &SourceMap, _id: FileId) -> ExitCode {
    missing_tool("verify")
}

/// `lang0 اختبر ملف.nahj [--مهلة ثواني] [--دالة اسم]`: each function in a process of its own (`--دالة`), so one that never
/// ends is stopped alone.
#[cfg(feature = "contract-tests")]
fn contract_tests_cmd(mut args: Vec<String>) -> ExitCode {
    use lang0::ctest;
    let secs = take_flag(&mut args, &["--مهلة", "--مهله", "--timeout"]);
    let ms = match &secs {
        None => ctest::HARD_MS,
        Some(v) => match v.as_deref().and_then(|v| lang0::stdlib::latin_digits(v).parse::<f64>().ok()) {
            Some(s) if s >= 0.1 && s <= 3600.0 => (s * 1000.0) as u64,
            _ => {
                eprintln!("يتطلب «--مهلة» عدد الثواني، مثل --مهلة 2");
                return ExitCode::from(2);
            }
        },
    };
    let seed = match take_flag(&mut args, &["--بذرة", "--بذره", "--seed"]).map(|v| v.and_then(|v| lang0::stdlib::latin_digits(&v).parse::<u64>().ok())) {
        None => 0,
        Some(Some(n)) => n,
        Some(None) => {
            eprintln!("يتطلب «--بذرة» عددًا صحيحًا، مثل --بذرة 7");
            return ExitCode::from(2);
        }
    };
    let only = take_flag(&mut args, &["--دالة", "--داله", "--function"]).flatten();
    let Some(path) = args.get(1).cloned().map(with_ext) else {
        eprint!("{}", usage());
        return ExitCode::from(2);
    };
    let (sm, id) = match load(&path) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    let text = sm.get(id).text.clone();
    if let Some(name) = only {
        lang0::stdlib::mem::set_probe(live_bytes);
        lang0::stdlib::mem::set_limit(512 << 20);
        let code = ctest::run_one(&path, &text, &name, ms, seed);
        let _ = io::stdout().flush();
        std::process::exit(code as i32);
    }
    let prog = match lang0::parser::parse(&text, id) {
        Ok(p) => p,
        Err(diags) => {
            eprint!("{}", diag::render(&diags, &sm));
            return ExitCode::from(1);
        }
    };
    let targets = ctest::targets(&prog, &text);
    if targets.is_empty() {
        println!(
            "لا توجد دوال لها شروط ({} / {}) في هذا الملف.",
            lang0::w!(ctx.requires),
            lang0::w!(ctx.ensures)
        );
        return ExitCode::SUCCESS;
    }
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("تعذّرت إعادة تشغيل البرنامج: {e}");
            return ExitCode::from(1);
        }
    };
    let mut counts = [0usize; 4]; // clean, broken, out of time, skipped
    for (name, why) in &targets {
        let code = match why {
            Some(why) => {
                println!("- «{name}»: جرى تجاوزها، {why}");
                ctest::SKIPPED
            }
            None => {
                let _ = io::stdout().flush();
                let secs = format!("{}", ms as f64 / 1000.0);
                let mut child = std::process::Command::new(&exe);
                child.args(["اختبر", &path, "--دالة", name, "--مهلة", &secs, "--بذرة", &seed.to_string()]);
                let on = config::nahw();
                let pieces: Vec<&str> =
                    [(on.huwa, lang0::w!(ctx.is)), (on.baad, lang0::w!(ctx.after_op)), (on.hayy, lang0::w!(ctx.live))].iter().filter(|p| p.0).map(|p| p.1).collect();
                if !pieces.is_empty() {
                    child.args(["--نحو", &pieces.join(",")]);
                }
                match child.status() {
                    Ok(s) => s.code().map_or(ctest::SKIPPED, |c| c as u8),
                    Err(e) => {
                        eprintln!("تعذّرت إعادة تشغيل البرنامج: {e}");
                        return ExitCode::from(1);
                    }
                }
            }
        };
        counts[match code {
            ctest::OK => 0,
            ctest::BROKEN => 1,
            ctest::SLOW => 2,
            _ => 3,
        }] += 1;
    }
    println!("\nالدوال: {}. بلا كسر: {}، انكسر: {}، انتهت المهلة: {}، جرى تجاوزها: {}.", targets.len(), counts[0], counts[1], counts[2], counts[3]);
    if counts[1] > 0 { ExitCode::from(1) } else { ExitCode::SUCCESS }
}
#[cfg(not(feature = "contract-tests"))]
fn contract_tests_cmd(_args: Vec<String>) -> ExitCode {
    missing_tool("contract-tests")
}

/// `lang0 ابنِ ملف.nahj [-o اسم.exe]`: one executable that runs the program with nothing installed (`bundle`).
fn build_cmd(mut args: Vec<String>, options: String) -> ExitCode {
    let out = take_flag(&mut args, &["-o", "--مخرج", "--out"]);
    let (Some(path), 2) = (args.get(1).cloned().map(with_ext), args.len()) else {
        eprint!("{}", usage());
        return ExitCode::from(2);
    };
    let (sm, id) = match load(&path) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    if bridge::uses_bridge(&sm.get(id).text) {
        eprintln!("يستعمل هذا البرنامج بايثون، فلا يمكن حزمه في ملف واحد. يحتاج من يشغّله إلى بايثون.");
        return ExitCode::from(1);
    }
    let main = std::path::Path::new(&path);
    let mut out = match out {
        None => main.with_extension(std::env::consts::EXE_EXTENSION),
        Some(Some(o)) => std::path::PathBuf::from(o),
        Some(None) => {
            eprintln!("يتطلب «-o» اسم ملف الناتج، مثل -o برنامجي.exe");
            return ExitCode::from(2);
        }
    };
    // always the system's executable ending: a source file can then never be the output
    let ext = std::env::consts::EXE_EXTENSION;
    if !ext.is_empty() && !out.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) {
        let mut s = out.into_os_string();
        s.push(".");
        s.push(ext);
        out = s.into();
    }
    if out == main || out.extension().is_some_and(config::is_source_ext) {
        eprintln!("الملف الناتج هو ملف البرنامج نفسه. اختر اسمًا آخر بـ-o.");
        return ExitCode::from(2);
    }
    let mut sources = SourceMap::new();
    let files = match lang0::bundle::collect(main, &mut sources) {
        Ok(f) => f,
        Err(diags) => {
            eprint!("{}", diag::render(&diags, &sources));
            return ExitCode::from(1);
        }
    };
    // warnings are for whoever builds; the built program does not repeat them
    for f in &files {
        let mut one = SourceMap::new();
        let fid = one.add(f.0.clone(), f.1.clone());
        let warns = lang0::warnings(&one, fid);
        if !warns.is_empty() {
            eprint!("{}", diag::render(&warns, &one));
        }
    }
    let count = files.len();
    let program = lang0::bundle::Program { options, files };
    match std::env::current_exe().and_then(|me| lang0::bundle::write(&me, &out, &program)) {
        Ok(bytes) => {
            println!("بنيت «{}» ({:.1} م.ب، ملفات البرنامج: {count}).", out.display(), bytes as f64 / 1048576.0);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("تعذّرت كتابة «{}»: {e} (إذا كان البرنامج قيد التشغيل، فأغلقه وحاول مجددًا).", out.display());
            ExitCode::from(1)
        }
    }
}

/// The run of a built program: what a plain run does, with the program taken from the executable itself.
fn run_built(program: &lang0::bundle::Program) -> ExitCode {
    lang0::stdlib::mem::set_probe(live_bytes);
    let mut list = Vec::new();
    for part in program.options.split(',').filter(|p| !p.is_empty()) {
        if part == "memo" {
            #[cfg(memo)]
            lang0::vm::memo::set_enabled(true);
        } else {
            list.push(part);
        }
    }
    if !list.is_empty() {
        nahw_flag(&list.join(","));
    }
    let mut sm = SourceMap::new();
    let (name, text) = &program.files[0];
    let id = sm.add(name.clone(), text.clone());
    let result = {
        let stdin = io::stdin();
        let mut input = StdinInput::new(stdin.lock());
        let stdout = io::stdout();
        let mut out = lang0::arabic_term::ArabicOut::new(stdout.lock());
        let r = lang0::run_source(&mut sm, id, &mut Io { input: &mut input, out: &mut out });
        let _ = out.flush();
        r
    };
    let code = match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(diags) => {
            eprint!("{}", diag::render(&diags, &sm));
            ExitCode::from(1)
        }
    };
    keep_window_open();
    code
}

/// Opened by a double click, the console window is ours alone and closes with us: wait, so that the output can be read.
fn keep_window_open() {
    #[cfg(windows)]
    {
        use std::io::IsTerminal;
        extern "system" {
            fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        }
        let mut ids = [0u32; 2];
        // SAFETY: the buffer holds the two entries it says
        let alone = unsafe { GetConsoleProcessList(ids.as_mut_ptr(), 2) } == 1;
        if alone && io::stdin().is_terminal() && io::stdout().is_terminal() {
            use lang0::arabic_term::{mode, render, Mode};
            let text = "انتهى البرنامج. اضغط Enter للخروج.";
            match mode() {
                Mode::Logical => println!("\n{text}"),
                m => println!("\n{}", render(text, m == Mode::Conhost)),
            }
            let _ = io::stdin().read_line(&mut String::new());
        }
    }
}

/// `--نحو هو،بعد،حي`: switches on optional grammar pieces for this run (they are all off by default).
fn nahw_flag(list: &str) {
    let mut on = config::Nahw::default();
    for part in list.split(|c| c == ',' || c == '،') {
        let p = lang0::lexer::normalize_ident(part.trim());
        match p.as_str() {
            _ if p == lang0::wn!(ctx.is) => on.huwa = true,
            _ if p == lang0::wn!(ctx.after_op) => on.baad = true,
            _ if p == lang0::wn!(ctx.live) => on.hayy = true,
            _ => eprintln!("لا توجد قطعة باسم «{part}»."),
        }
    }
    config::set_nahw_for_run(on);
}

/// Writes everything but its first `skip` bytes (what the fast path already printed before the engine took the program over).
struct SkipWriter<'a> {
    skip: usize,
    inner: &'a mut dyn Write,
}

impl Write for SkipWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let k = self.skip.min(buf.len());
        self.skip -= k;
        if k < buf.len() {
            self.inner.write_all(&buf[k..])?;
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

fn main() -> ExitCode {
    lang0::interp::big_stack::install_hook();
    // a built program (`ابنِ`) is only its program: the command line is not read as ours
    match lang0::bundle::load_own() {
        Ok(Some(program)) => return run_built(program),
        Ok(None) => {}
        Err(()) => {
            eprintln!("هذا الملف التنفيذي تالف (ينقصه جزء). انسخه أو أعد بناءه.");
            return ExitCode::from(1);
        }
    }
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut options = String::new();
    if let Some(Some(list)) = take_flag(&mut args, &["--نحو", "--nahw"]) {
        nahw_flag(&list);
        options = list.replace('،', ",");
    }
    if let Some(n) = take_flag(&mut args, &["--لحظات", "--rounds"]) {
        match n.and_then(|s| lang0::stdlib::latin_digits(&s).parse::<usize>().ok()) {
            Some(n) if n > 0 => lang0::stdlib::arduino::set_loop_rounds(n),
            _ => {
                eprintln!("يتطلب «--لحظات» عددًا أكبر من صفر.");
                return ExitCode::from(2);
            }
        }
    }
    // `--json`: the program's own output goes to stdout as usual; one JSON line with the result and the
    // structured diagnostics goes to stderr at the end (used by the editor). `--name` sets the file name shown in messages.
    let json_mode = match args.iter().position(|a| a == "--json" || a == "--جيسون") {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    };
    // `--echo-input`: `اسأل` prints the user's answer + newline after its prompt (reads like a conversation).
    // `--echo-marked`: same, with the answer wrapped in U+E000/U+E001 so the editor can colour it.
    if let Some(i) = args.iter().position(|a| a == "--echo-input" || a == "--صدى") {
        args.remove(i);
        lang0::stdlib::set_echo_input(1);
    }
    if let Some(i) = args.iter().position(|a| a == "--echo-marked") {
        args.remove(i);
        lang0::stdlib::set_echo_input(2);
    }
    // `--ذاكرة 64م` (also `--ذاكرة=64م`, `--memory`): the memory limit of page 09. `--تقرير` (`--report`): the run report.
    lang0::stdlib::mem::set_probe(live_bytes);
    const MEM_FLAGS: [&str; 3] = ["--ذاكرة", "--ذاكره", "--memory"];
    if let Some(i) = args.iter().position(|a| a.split_once('=').is_some_and(|(f, _)| MEM_FLAGS.contains(&f))) {
        let v = args[i].split_once('=').map(|(_, v)| v.to_string()).unwrap_or_default();
        args[i] = MEM_FLAGS[0].to_string();
        args.insert(i + 1, v);
    }
    if let Some(i) = args.iter().position(|a| MEM_FLAGS.contains(&a.as_str())) {
        args.remove(i);
        let v = if i < args.len() { args.remove(i) } else { String::new() };
        match parse_limit(&v) {
            Some(n) => lang0::stdlib::mem::set_limit(n),
            None => {
                eprintln!("يتطلب «--ذاكرة» عددًا صحيحًا موجبًا مع ك أو م أو ج (مثل --ذاكرة 64م)، والقيمة هنا «{v}».");
                return ExitCode::from(2);
            }
        }
    }
    // `--تذكر` (`--memo`): the pieces «تذكّر» (A5), off by default: pure functions that recurse explosively keep their results
    if let Some(i) = args.iter().position(|a| matches!(a.as_str(), "--تذكر" | "--تذكّر" | "--memo")) {
        args.remove(i);
        options.push_str(",memo");
        #[cfg(memo)]
        lang0::vm::memo::set_enabled(true);
    }
    // `--محاكاة`: the registers of `استخدم خطر` become a fake space that prints every access
    if let Some(i) = args.iter().position(|a| a == "--محاكاة" || a == "--محاكاه" || a == "--simulate") {
        args.remove(i);
        lang0::stdlib::arduino::set_simulate(true);
    }
    let report = match args.iter().position(|a| a == "--تقرير" || a == "--report") {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    };
    let started = std::time::Instant::now();
    let display_name = take_flag(&mut args, &["--name", "--اسم"]).flatten();
    // `--live [--repl]`: the editor's streaming protocol (see repl_cli.rs). `--repl` keeps the process as a REPL after the run.
    let live = match args.iter().position(|a| a == "--live") {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    };
    let keep_repl = match args.iter().position(|a| a == "--repl") {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    };
    if let Some(i) = args.iter().position(|a| matches!(a.as_str(), "--vm" | "--آلة" | "--الة" | "--آله" | "--اله")) {
        args.remove(i);
        lang0::vm::set_enabled(true);
    }
    // `--مفسّر` (also `--مفسر`, `--interp`): the tree interpreter, whatever else is selected
    if let Some(i) = args.iter().position(|a| a == "--مفسّر" || a == "--مفسر" || a == "--interp") {
        args.remove(i);
        lang0::vm::set_interpreter(true);
    }
    // `--vm-report`: after the run, one line on stderr: `native` (the VM ran the program) or `fallback: REASON`
    let vm_report = match args.iter().position(|a| a == "--vm-report" || a == "--تقرير_الآلة" || a == "--تقرير_الالة") {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    };
    // `--سريع` (`--fast`): the opt-in fast path; with `--اشرح` (`--explain`) it says why a program did not take it
    let fast = match args.iter().position(|a| config::FAST_FLAGS.contains(&a.as_str())) {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    };
    let fast_explain = match args.iter().position(|a| config::FAST_EXPLAIN_FLAGS.contains(&a.as_str())) {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    };
    let first = args.first().map(|a| lang0::lexer::normalize_ident(a));
    let (cmd, file) = match first.as_deref() {
        None => {
            eprint!("{}", usage());
            return ExitCode::from(2);
        }
        Some("نسخة") | Some("--version") | Some("version") => {
            println!("{} {}", config::LANG_NAME_AR, config::VERSION);
            return ExitCode::SUCCESS;
        }
        Some("مساعدة") | Some("--help") | Some("help") => {
            print!("{}", usage());
            return ExitCode::SUCCESS;
        }
        Some("جلسة") | Some("جلسه") | Some("repl") | Some("session") => return ExitCode::from(lang0::repl_cli::run_terminal() as u8),
        Some("حول") | Some("convert") => return convert_cmd(args),
        Some("نسق") | Some("fmt") | Some("format") => return fmt_cmd(args),
        Some("أردوينو") | Some("اردوينو") | Some("arduino") => return arduino_cmd(args),
        Some("اختبر") | Some("test") => return contract_tests_cmd(args),
        Some("ابن") | Some("ابنِ") | Some("build") => return build_cmd(args, options),
        Some("شغل") | Some("run") => ("run", args.get(1).cloned()),
        Some("افحص") | Some("check") => ("check", args.get(1).cloned()),
        Some("تحقق") | Some("verify") => ("verify", args.get(1).cloned()),
        Some(_) => ("run", args.first().cloned()),
    };
    let Some(path) = file.map(with_ext) else {
        eprint!("{}", usage());
        return ExitCode::from(2);
    };
    let (mut sm, id) = match load(&path) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    // a program that uses the Python bridge runs in the optional component (lang0-python.exe) when it is next to this executable
    if cmd == "run" {
        if let Some(code) = bridge::delegate(&sm.get(id).text) {
            return code;
        }
    }
    if live && cmd == "run" {
        let text = sm.get(id).text.clone();
        let name = display_name.unwrap_or_else(|| path.clone());
        let ok = lang0::repl_cli::run_live(&text, &name, keep_repl);
        return if ok { ExitCode::SUCCESS } else { ExitCode::from(1) };
    }
    if json_mode && cmd == "run" {
        let text = sm.get(id).text.clone();
        let mut sm = SourceMap::new();
        let name = display_name.unwrap_or_else(|| path.clone());
        let id = sm.add(&name, text);
        let stdin = io::stdin();
        let mut input = StdinInput::new(stdin.lock());
        let stdout = io::stdout();
        let mut out = lang0::arabic_term::ArabicOut::new(stdout.lock());
        let warns = lang0::warnings(&sm, id);
        let r = lang0::run_source(&mut sm, id, &mut Io { input: &mut input, out: &mut out });
        let _ = out.flush();
        if vm_report {
            eprintln!("{}", lang0::vm::report_line());
        }
        if report {
            memory_report(started);
        }
        eprintln!("{}", lang0::json::run_report_with(None, &r, &warns, &sm, id));
        return if r.is_ok() { ExitCode::SUCCESS } else { ExitCode::from(1) };
    }
    if cmd == "verify" {
        return verify_cmd(&sm, id);
    }
    // warnings (never failures) are shown under their lines before anything runs
    let warns = lang0::warnings(&sm, id);
    if !warns.is_empty() {
        eprint!("{}", diag::render(&warns, &sm));
    }
    let result = if cmd == "check" {
        lang0::check_source(&sm, id).map(|_| println!("اكتمل الفحص دون أخطاء."))
    } else {
        let stdin = io::stdin();
        let mut input = StdinInput::new(stdin.lock());
        let stdout = io::stdout();
        let mut out = lang0::arabic_term::ArabicOut::new(stdout.lock());
        // the fast path: only a plain run (the flags that watch the engine, the memory limit and the memo pieces stay on the engine)
        let mut skip = 0usize;
        if fast {
            let plain = !report && !vm_report && !options.contains("memo") && !lang0::stdlib::mem::limited();
            #[cfg(feature = "fast")]
            let outcome = if plain {
                let text = sm.get(id).text.clone();
                let prog_args: Vec<String> = args.iter().skip(if matches!(first.as_deref(), Some("شغل") | Some("run")) { 2 } else { 1 }).cloned().collect();
                Some(lang0::fast::try_run(&text, &path, &prog_args, &mut out))
            } else {
                None
            };
            #[cfg(feature = "fast")]
            match outcome {
                Some(lang0::fast::Outcome::Done) => {
                    let _ = out.flush();
                    return ExitCode::SUCCESS;
                }
                Some(lang0::fast::Outcome::Fallback { reason, skip: n, note }) => {
                    skip = n;
                    if note {
                        eprintln!("{}", config::FAST_FELL_BACK);
                    }
                    if fast_explain {
                        eprintln!("{}{}", config::FAST_REASON, reason);
                    }
                }
                None => eprintln!("{}", config::FAST_FELL_BACK),
            }
            #[cfg(not(feature = "fast"))]
            {
                let _ = (plain, fast_explain);
                eprintln!("{}", config::FAST_MISSING);
            }
        }
        let mut skipper = SkipWriter { skip, inner: &mut out };
        let r = lang0::run_source(&mut sm, id, &mut Io { input: &mut input, out: &mut skipper });
        let _ = out.flush();
        if vm_report {
            eprintln!("{}", lang0::vm::report_line());
        }
        if report {
            memory_report(started);
        }
        r
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(diags) => {
            eprint!("{}", diag::render(&diags, &sm));
            ExitCode::from(1)
        }
    }
}
