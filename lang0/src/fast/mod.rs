//! المسار السريع الاختياري (`--سريع`): استنتاج أنواع ثم رست ثم `rustc -O` ثم تشغيل الناتج.
//!
//! * `infer.rs` يستنتج الأنواع (برنامج «محكم» أو «مرنّ») و`range.rs` يحلّل المجالات و`emit.rs` يولّد رست ذاتيًّا
//!   (بيئة التشغيل في `l0.txt`، بلا مكتبات: يكفي `rustc` وحده).
//! * أي فشل (الاستنتاج يرفض، أو لا يترجم الرست، أو لا يوجد `rustc`) يرجع للمحرك العادي. وأي شيء يحدث أثناء التشغيل
//!   مما لا يغطيه المسار السريع (تجاوز i64، نص غير معروف، خطأ تشغيل) يخرج برمز خاص فيعيد المحرك تشغيل البرنامج من أوله
//!   وهو يتخطى ما طُبع فعلًا، فالمخرجات ورمز الخروج والتشخيصات هي نفسها بالبناء.
//! * النواتج تُخزَّن مؤقتًا بمفتاح (المصدر + نسخة المولّد + نسخة rustc) فلا يُعاد الترجمة.
//!
//! لا يدخل هذا في بناء الويب ولا في النواة الخفيفة: الميزة `fast`.

// the spike code keeps a few fields and helpers that nothing reads yet
#![allow(dead_code, unused_variables)]

mod emit;
mod infer;
mod range;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// رمز خروج البرنامج المولَّد: لا أستطيع إكمال هذا البرنامج (تجاوز، نص غير معروف...).
const EXIT_CANNOT: i32 = 86;
/// رمز خروج البرنامج المولَّد: خطأ تشغيل (يعيد المحرك التشغيل ليُظهر رسالته).
const EXIT_ERROR: i32 = 87;
/// مهلة الاستنتاج والتوليد.
const ANALYZE_TIMEOUT: Duration = Duration::from_secs(10);
/// مهلة `rustc`.
const RUSTC_TIMEOUT: Duration = Duration::from_secs(60);
/// أكثر عدد ملفات تنفيذية تبقى في المخبأ.
const CACHE_KEEP: usize = 200;

const fn fnv(seed: u64, bytes: &[u8]) -> u64 {
    let mut h = seed;
    let mut i = 0;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(0x100000001b3);
        i += 1;
    }
    h
}

/// بصمة المولّد: نص ملفاته نفسها، فأي تعديل عليه يُبطل المخبأ تلقائيًّا.
const EMITTER_FP: u64 = {
    let mut h = 0xcbf29ce484222325u64;
    h = fnv(h, include_bytes!("emit.rs"));
    h = fnv(h, include_bytes!("infer.rs"));
    h = fnv(h, include_bytes!("range.rs"));
    h = fnv(h, include_bytes!("l0.txt"));
    h
};

/// نتيجة محاولة المسار السريع.
pub enum Outcome {
    /// ركض البرنامج كله بالمسار السريع (خرج بالرمز 0).
    Done,
    /// يكمل المحرك: `skip` بايتًا من المخرجات طُبعت فعلًا فيجب تخطيها، و`note` هل يُقال للمستخدم أنه رجع للمحرك.
    Fallback { reason: String, skip: usize, note: bool },
}

/// يحاول تشغيل البرنامج بالمسار السريع، ويكتب مخرجاته في `out`. `args` وسائط البرنامج.
pub fn try_run(src: &str, path: &str, args: &[String], out: &mut dyn Write) -> Outcome {
    let fb = |reason: String, note: bool| Outcome::Fallback { reason, skip: 0, note };
    let Some(rustc) = find_rustc() else {
        return fb("لا يوجد rustc في PATH".into(), true);
    };
    let Some(dir) = cache_dir() else {
        return fb("تعذّر إنشاء مجلد المخبأ".into(), true);
    };
    let version = match rustc_version(&rustc, &dir) {
        Some(v) => v,
        None => return fb("تعذّر تشغيل rustc".into(), true),
    };
    let key = cache_key(src, &version);
    let exe = dir.join(format!("{key}{}", std::env::consts::EXE_SUFFIX));
    let fail = dir.join(format!("{key}.fail"));
    if !exe.is_file() {
        if let Ok(why) = std::fs::read_to_string(&fail) {
            return fb(why, true);
        }
        let rs = match generate(src, path) {
            Ok(rs) => rs,
            Err(why) => return fb(why, true),
        };
        match compile(&rustc, &dir, &key, &rs, &exe) {
            Ok(()) => prune(&dir, &exe),
            Err(Compile::Failed(why)) => {
                let _ = std::fs::write(&fail, &why);
                return fb(why, true);
            }
            Err(Compile::Transient(why)) => return fb(why, true),
        }
    } else {
        touch(&exe);
    }
    run_exe(&exe, args, out)
}

// ---------------------------------------------------------------- التوليد

/// يحلّل ويستنتج ويولّد الرست، في خيط بمكدّس كبير ومهلة. `Err` = سبب الرجوع للمحرك.
fn generate(src: &str, path: &str) -> Result<String, String> {
    let (src, path) = (src.to_string(), path.to_string());
    let (tx, rx) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new().name("nahj-fast-analyze".into()).spawn(move || {
        let r = crate::interp::big_stack::run("nahj-fast-infer", &|_| analyze(&src, &path));
        let _ = tx.send(r);
    });
    if spawned.is_err() {
        return Err("تعذّر بدء خيط التحليل".into());
    }
    match rx.recv_timeout(ANALYZE_TIMEOUT) {
        Ok(Some(r)) => r,
        Ok(None) => Err("تعطّل التحليل الداخلي".into()),
        Err(_) => Err("انتهت مهلة التحليل".into()),
    }
}

fn analyze(src: &str, path: &str) -> Result<String, String> {
    let mut sm = crate::span::SourceMap::new();
    let file = sm.add(path, src);
    let prog = crate::parser::parse(src, file).map_err(|d| format!("تعذّر التحليل النحوي ({} خطأ)", d.len()))?;
    let mut cx = infer::Cx::new(&prog);
    cx.run(&prog);
    if let Some(f) = cx.fns.iter().find(|f| f.is_main && f.flex.is_some()) {
        let x = f.flex.as_ref().unwrap();
        return Err(format!("البرنامج مرن الأنواع: {} (السطر {})", x.reason, infer::line_of(&sm, x.span)));
    }
    Ok(emit::emit(&cx, &prog, &sm, true))
}

// ---------------------------------------------------------------- الترجمة

enum Compile {
    /// فشل ثابت (الرست لا يترجم): يُحفظ فلا يُعاد.
    Failed(String),
    /// فشل عابر (مهلة، تعذّر التشغيل): لا يُحفظ.
    Transient(String),
}

fn compile(rustc: &Path, dir: &Path, key: &str, rs: &str, exe: &Path) -> Result<(), Compile> {
    let pid = std::process::id();
    let src = dir.join(format!("{key}.{pid}.rs"));
    let tmp = dir.join(format!("{key}.{pid}.tmp{}", std::env::consts::EXE_SUFFIX));
    let log = dir.join(format!("{key}.{pid}.log"));
    std::fs::write(&src, rs).map_err(|e| Compile::Transient(format!("تعذّرت الكتابة في المخبأ: {e}")))?;
    let logf = std::fs::File::create(&log).map_err(|e| Compile::Transient(format!("تعذّرت الكتابة في المخبأ: {e}")))?;
    let logf2 = logf.try_clone().map_err(|e| Compile::Transient(e.to_string()))?;
    let mut child = Command::new(rustc)
        .args(["--edition", "2021", "-C", "opt-level=3", "-C", "codegen-units=1", "-C", "debuginfo=0", "-A", "warnings", "--crate-name", "nahj_fast", "-o"])
        .arg(&tmp)
        .arg(&src)
        .stdin(Stdio::null())
        .stdout(Stdio::from(logf))
        .stderr(Stdio::from(logf2))
        .spawn()
        .map_err(|e| Compile::Transient(format!("تعذّر تشغيل rustc: {e}")))?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if started.elapsed() > RUSTC_TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(15)),
            Err(_) => break None,
        }
    };
    let text = std::fs::read_to_string(&log).unwrap_or_default();
    // NAHJ_FAST_KEEP=1 keeps the emitted Rust and rustc's log beside the cache entry (for looking at what was generated)
    let keep = std::env::var_os("NAHJ_FAST_KEEP").is_some();
    let pdb = tmp.with_extension("pdb");
    let _ = std::fs::remove_file(&pdb);
    let cleanup = |also_src: bool| {
        if keep {
            return;
        }
        let _ = std::fs::remove_file(&log);
        if also_src {
            let _ = std::fs::remove_file(&src);
        }
    };
    let result = match status {
        None => {
            let _ = std::fs::remove_file(&tmp);
            cleanup(true);
            return Err(Compile::Transient("انتهت مهلة rustc".into()));
        }
        Some(s) if s.success() && tmp.is_file() => {
            if std::fs::rename(&tmp, exe).is_err() && !exe.is_file() {
                let _ = std::fs::remove_file(&tmp);
                cleanup(true);
                return Err(Compile::Transient("تعذّر حفظ الناتج في المخبأ".into()));
            }
            let _ = std::fs::remove_file(&tmp);
            Ok(())
        }
        Some(_) => {
            let _ = std::fs::remove_file(&tmp);
            let first = text.lines().find(|l| l.starts_with("error")).unwrap_or("").trim();
            Err(Compile::Failed(format!("رفض rustc الرست المولَّد: {first}")))
        }
    };
    cleanup(true);
    result
}

/// يحذف أقدم النواتج إن زاد عددها عن الحد (لا يمسّ إلا ملفات المخبأ نفسها).
fn prune(dir: &Path, keep: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let ext = std::env::consts::EXE_EXTENSION;
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = rd
        .flatten()
        .filter(|e| {
            let p = e.path();
            let stem = p.file_stem().and_then(|n| n.to_str()).unwrap_or("");
            stem.len() == 32 && stem.bytes().all(|b| b.is_ascii_hexdigit()) && p.extension().and_then(|x| x.to_str()).unwrap_or("") == ext
        })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if files.len() <= CACHE_KEEP {
        return;
    }
    files.sort();
    for (_, p) in files.iter().take(files.len() - CACHE_KEEP) {
        if p != keep {
            let _ = std::fs::remove_file(p);
        }
    }
}

fn touch(p: &Path) {
    if let Ok(f) = std::fs::OpenOptions::new().write(true).open(p) {
        let _ = f.set_modified(std::time::SystemTime::now());
    }
}

// ---------------------------------------------------------------- التشغيل

fn run_exe(exe: &Path, args: &[String], out: &mut dyn Write) -> Outcome {
    let mut child = match Command::new(exe).args(args).stdin(Stdio::inherit()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
        Ok(c) => c,
        Err(e) => return Outcome::Fallback { reason: format!("تعذّر تشغيل الناتج: {e}"), skip: 0, note: true },
    };
    let mut so = child.stdout.take().expect("piped");
    let mut buf = vec![0u8; 1 << 16];
    let mut sent = 0usize;
    loop {
        match so.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let _ = out.write_all(&buf[..n]);
                let _ = out.flush();
                sent += n;
            }
            Err(_) => break,
        }
    }
    let code = child.wait().ok().and_then(|s| s.code());
    match code {
        Some(0) => Outcome::Done,
        Some(EXIT_ERROR) => Outcome::Fallback { reason: "خطأ تشغيل: يعيد المحرك التشغيل ليُظهره".into(), skip: sent, note: false },
        Some(EXIT_CANNOT) => Outcome::Fallback { reason: "حالة لا يغطيها المسار السريع أثناء التشغيل (عدد كبير، نص غير معتاد...)".into(), skip: sent, note: true },
        other => Outcome::Fallback { reason: format!("انتهى الناتج بحالة غير متوقعة ({other:?})"), skip: sent, note: true },
    }
}

// ---------------------------------------------------------------- البيئة

fn find_rustc() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let names: &[&str] = if cfg!(windows) { &["rustc.exe"] } else { &["rustc"] };
    for dir in std::env::split_paths(&path) {
        for n in names {
            let p = dir.join(n);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// `rustc -vV` (about 100 ms through the rustup shim), remembered in the cache folder beside a cheap fingerprint of the
/// installation: a stale answer only changes the cache key, and the cached programs are standalone, so it can do no harm.
fn rustc_version(rustc: &Path, dir: &Path) -> Option<String> {
    let mtime = |p: &Path| std::fs::metadata(p).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    let rustup_home = std::env::var_os("RUSTUP_HOME").map(PathBuf::from).or_else(|| std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(|h| PathBuf::from(h).join(".rustup")));
    let print = format!(
        "{}|{}|{}|{}|{}",
        rustc.display(),
        std::fs::metadata(rustc).map_or(0, |m| m.len()),
        mtime(rustc),
        std::env::var("RUSTUP_TOOLCHAIN").unwrap_or_default(),
        rustup_home.map_or(0, |h| mtime(&h.join("settings.toml")))
    );
    let memo = dir.join("rustc-version.txt");
    if let Ok(t) = std::fs::read_to_string(&memo) {
        if let Some((first, rest)) = t.split_once('\n') {
            if first == print && !rest.is_empty() {
                return Some(rest.to_string());
            }
        }
    }
    let o = Command::new(rustc).arg("-vV").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    if !o.status.success() {
        return None;
    }
    let v = String::from_utf8_lossy(&o.stdout).into_owned();
    let _ = std::fs::write(&memo, format!("{print}\n{v}"));
    Some(v)
}

fn cache_dir() -> Option<PathBuf> {
    let base = if let Some(d) = std::env::var_os("NAHJ_FAST_CACHE") {
        PathBuf::from(d)
    } else if cfg!(windows) {
        match std::env::var_os("LOCALAPPDATA") {
            Some(d) => PathBuf::from(d).join("nahj").join("fast-cache"),
            None => std::env::temp_dir().join("nahj-fast-cache"),
        }
    } else if let Some(d) = std::env::var_os("XDG_CACHE_HOME") {
        PathBuf::from(d).join("nahj").join("fast-cache")
    } else if let Some(d) = std::env::var_os("HOME") {
        PathBuf::from(d).join(".cache").join("nahj").join("fast-cache")
    } else {
        std::env::temp_dir().join("nahj-fast-cache")
    };
    std::fs::create_dir_all(&base).ok().map(|_| base)
}

/// 32 خانة ست عشرية: بصمتان من 64 بتًّا للمصدر ونسخة المولّد ونسخة rustc.
fn cache_key(src: &str, rustc_version: &str) -> String {
    let mut parts: Vec<u8> = Vec::new();
    parts.extend_from_slice(src.as_bytes());
    parts.push(0xFF);
    parts.extend_from_slice(&EMITTER_FP.to_le_bytes());
    parts.extend_from_slice(crate::config::VERSION.as_bytes());
    parts.push(0xFF);
    parts.extend_from_slice(rustc_version.as_bytes());
    format!("{:016x}{:016x}", fnv(0xcbf29ce484222325, &parts), fnv(0x84222325cbf29ce4, &parts))
}
