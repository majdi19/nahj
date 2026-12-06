//! برنامج يستعمل مكتبة ليست في مفسّر المحرر (مثل «نافذة»): نترجمه بمترجم x64 الموجود بجانب البرنامج، ثم نشغّل الملف الناتج
//! (نافذته مستقلة، وما يطبعه يصل لوحة الناتج). الأحداث «nahj-run» (نفس شكل live.rs): built · out {text} · kept {text = مجلد} ·
//! unsupported {text = رفض ميزة من المترجم} · buildfail {text = خطأ بناء} · exit {code, stopped, timedOut, truncated, text = stderr}.
//! الإيقاف يقتل العملية التي أطلقناها نحن (برقمها وأبنائها) فقط.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::live::{kill_tree, Ev};

/// المكان الوحيد الذي يُسمّى فيه ملف المترجم: يشحنه المثبّت بجانب midad.exe (ومعه مجلد «حزم»).
pub const X64_COMPILER: &str = "nahj-x64.exe";

const BUILD_LIMIT: Duration = Duration::from_secs(60);
const MAX_OUT: usize = 4 * 1024 * 1024;

const K_NONE: u8 = 0;
const K_STOP: u8 = 1;
const K_TIMEOUT: u8 = 2;
const K_BIG: u8 = 3;

pub fn compiler_path() -> PathBuf {
    crate::bundled_tool(X64_COMPILER)
}

struct Run {
    /// رقم العملية التي تعمل الآن (المترجم ثم البرنامج)، و0 إن لم يكن
    pid: AtomicU32,
    kill: AtomicU8,
    exited: AtomicBool,
}

static CUR: Mutex<Option<Arc<Run>>> = Mutex::new(None);

#[derive(Serialize)]
pub struct X64Info {
    exists: bool,
    path: String,
}

#[tauri::command]
pub fn x64_info() -> X64Info {
    let p = compiler_path();
    X64Info { exists: p.is_file(), path: p.display().to_string() }
}

fn command(exe: &Path, cwd: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: بلا شاشة سوداء؛ نافذة البرنامج نفسه تظهر
    }
    cmd
}

/// يقرأ أنبوبًا قطعة قطعة، ويعطي النص الصالح (لا يقطع حرفًا عربيًا من وسطه). يتوقف إن تجاوز المجموع الحد.
fn pump(mut r: impl Read + Send + 'static, total: Arc<AtomicUsize>, run: Arc<Run>, mut emit: impl FnMut(String) + Send + 'static) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut carry: Vec<u8> = Vec::new();
        let mut buf = [0u8; 16384];
        while let Ok(n) = r.read(&mut buf) {
            if n == 0 {
                break;
            }
            if total.fetch_add(n, Ordering::Relaxed) + n > MAX_OUT {
                run.kill.store(K_BIG, Ordering::SeqCst);
                break;
            }
            carry.extend_from_slice(&buf[..n]);
            let mut valid = match std::str::from_utf8(&carry) {
                Ok(_) => carry.len(),
                Err(e) => e.valid_up_to(),
            };
            if carry.len() - valid >= 4 {
                valid = carry.len(); // بايتات غير صالحة فعلًا
            }
            if valid > 0 {
                emit(String::from_utf8_lossy(&carry[..valid]).into_owned());
                carry.drain(..valid);
            }
        }
        if !carry.is_empty() {
            emit(String::from_utf8_lossy(&carry).into_owned());
        }
    })
}

/// ينتظر العملية حتى تنتهي أو يطلب أحد قتلها أو تنتهي مهلتها (None = بلا مهلة: برنامج بنافذة). يرجّع رمز الخروج.
fn wait(run: &Run, child: &mut Child, limit: Option<Duration>) -> Option<i32> {
    let t0 = Instant::now();
    run.pid.store(child.id(), Ordering::SeqCst);
    let code = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st.code(),
            Ok(None) => {}
            Err(_) => break None,
        }
        if limit.is_some_and(|l| t0.elapsed() > l) {
            let _ = run.kill.compare_exchange(K_NONE, K_TIMEOUT, Ordering::SeqCst, Ordering::SeqCst);
        }
        if run.kill.load(Ordering::SeqCst) != K_NONE {
            kill_tree(child.id(), child);
            break None;
        }
        std::thread::sleep(Duration::from_millis(15));
    };
    run.pid.store(0, Ordering::SeqCst);
    code
}

/// المترجم يبحث عن وحدات المستخدم («استخدم محرك») بجانب ملف المصدر، ومصدرنا في مجلد مؤقت (نصه من المحرر، ولو لم يُحفظ):
/// ننسخ معه ملفات نهج المجاورة للملف المحفوظ. يرجّع المنسوخ ليُمسح بعد التشغيل.
fn copy_modules(from: &Path, to: &Path) -> Vec<PathBuf> {
    let mut copied = Vec::new();
    let Ok(entries) = std::fs::read_dir(from) else { return copied };
    for p in entries.flatten().map(|e| e.path()) {
        if copied.len() >= 200 {
            break;
        }
        let Some(name) = p.file_name() else { continue };
        let target = to.join(name);
        let small = std::fs::metadata(&p).is_ok_and(|m| m.is_file() && m.len() <= 2 * 1024 * 1024);
        if crate::fsio::is_source_file(&p) && small && !target.exists() && std::fs::copy(&p, &target).is_ok() {
            copied.push(target);
        }
    }
    copied
}

/// ما وضعناه نحن (المصدر ووحداته والناتج) يُمسح؛ ما كتبه البرنامج في المجلد المؤقت يبقى. يرجّع صح إن بقي المجلد.
fn clean(dir: &Path, ours: &[PathBuf]) -> bool {
    for f in ours {
        for _ in 0..20 {
            if std::fs::remove_file(f).is_ok() || !f.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100)); // ويندوز قد يمسك الملف لحظة بعد انتهاء العملية
        }
    }
    std::fs::remove_dir(dir).is_err() && dir.exists()
}

/// `program`: مسار ملف البرنامج المحفوظ (إن وُجد): مجلده هو مجلد عمل البرنامج. `limit_ms` = 0: بلا مهلة (برنامج بنافذة).
#[tauri::command]
pub fn x64_start(app: AppHandle, id: u64, src: String, name: String, program: Option<String>, limit_ms: u64) -> Result<(), String> {
    let compiler = compiler_path();
    if !compiler.is_file() {
        return Err(format!("المترجم «{}» غير موجود.", compiler.display()));
    }
    crate::live::stop_all(); // جلسة المفسّر السابقة
    stop_all();
    let name = crate::safe_name(&name);
    let dir = std::env::temp_dir().join("nahj-run").join(format!("{}-x64-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("تعذّر تجهيز مجلد التشغيل المؤقت: {e}"))?;
    let source = dir.join(&name);
    std::fs::write(&source, src.strip_prefix('\u{FEFF}').unwrap_or(&src)).map_err(|e| format!("تعذّرت كتابة الملف المؤقت: {e}"))?;
    let out_name = format!("{}.exe", Path::new(&name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "program".into()));
    let target = dir.join(&out_name);
    let cwd = program.as_deref().and_then(|p| Path::new(p).parent()).filter(|d| d.is_dir()).map(Path::to_path_buf);

    let mut ours = vec![source.clone(), target.clone()];
    if let Some(from) = &cwd {
        ours.extend(copy_modules(from, &dir));
    }

    let run = Arc::new(Run { pid: AtomicU32::new(0), kill: AtomicU8::new(K_NONE), exited: AtomicBool::new(false) });
    *CUR.lock().unwrap() = Some(run.clone());

    std::thread::spawn(move || {
        let send = {
            let app = app.clone();
            move |ev: Ev| {
                let _ = app.emit("nahj-run", Ev { id, ..ev });
            }
        };
        let done = |ev: Ev| {
            run.exited.store(true, Ordering::SeqCst);
            send(ev);
        };
        let flags = |ev: Ev| {
            let k = run.kill.load(Ordering::SeqCst);
            Ev { stopped: k == K_STOP, timed_out: k == K_TIMEOUT, truncated: k == K_BIG, ..ev }
        };

        // 1) الترجمة. أسماء نسبية: رسائل المترجم تعرض اسم الملف لا المسار المؤقت
        let mut cmd = command(&compiler, &dir);
        cmd.arg(&name).arg(&out_name);
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                clean(&dir, &ours);
                return done(Ev { kind: "buildfail", text: format!("تعذّر تشغيل المترجم: {e}"), ..Default::default() });
            }
        };
        let said = Arc::new(Mutex::new(String::new()));
        let total = Arc::new(AtomicUsize::new(0));
        let collect = |into: Arc<Mutex<String>>| move |t: String| into.lock().unwrap().push_str(&t);
        let h1 = pump(child.stdout.take().unwrap(), total.clone(), run.clone(), collect(said.clone()));
        let h2 = pump(child.stderr.take().unwrap(), total.clone(), run.clone(), collect(said.clone()));
        let code = wait(&run, &mut child, Some(BUILD_LIMIT));
        let _ = h1.join();
        let _ = h2.join();
        let stopped = run.kill.load(Ordering::SeqCst) == K_STOP;
        if stopped || code != Some(0) || !target.is_file() {
            clean(&dir, &ours);
            if stopped {
                return done(Ev { kind: "exit", stopped: true, ..Default::default() });
            }
            let mut text = said.lock().unwrap().trim().to_string();
            if run.kill.load(Ordering::SeqCst) == K_TIMEOUT {
                text = "لم تنتهِ الترجمة خلال 60 ثانية.".into();
            }
            // لا يطلب الرجوع إلى المفسّر إلا رفض ميزة. أخطاء النظام والمهلة وإخفاق التشغيل ليست رفضًا للغة.
            let unsupported = run.kill.load(Ordering::SeqCst) == K_NONE
                && code == Some(1)
                && text.lines().any(|line| {
                    line.starts_with("رفض: خارج الجزء المدعوم في x64: ") && line.ends_with(" [X031]")
                });
            let kind = if unsupported { "unsupported" } else { "buildfail" };
            return done(Ev { kind, text, code, ..Default::default() });
        }

        // 2) التشغيل
        let t0 = Instant::now();
        let work = cwd.clone().unwrap_or_else(|| dir.clone());
        let mut cmd = command(&target, &work);
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                clean(&dir, &ours);
                return done(Ev { kind: "buildfail", text: format!("تعذّر تشغيل البرنامج المترجم: {e}"), ..Default::default() });
            }
        };
        send(Ev { kind: "built", ..Default::default() });
        let total = Arc::new(AtomicUsize::new(0));
        let out_send = send.clone();
        let h1 = pump(child.stdout.take().unwrap(), total.clone(), run.clone(), move |text| out_send(Ev { kind: "out", text, ..Default::default() }));
        let errors = Arc::new(Mutex::new(String::new()));
        let h2 = pump(child.stderr.take().unwrap(), total.clone(), run.clone(), collect(errors.clone()));
        let code = wait(&run, &mut child, (limit_ms > 0).then(|| Duration::from_millis(limit_ms.max(500))));
        let ms = t0.elapsed().as_millis() as u64;
        let _ = h1.join();
        let _ = h2.join();
        // ما كتبه برنامج غير محفوظ في مجلده المؤقت يبقى، ونخبر صاحبه بمكانه
        if clean(&dir, &ours) && cwd.is_none() {
            send(Ev { kind: "kept", text: dir.display().to_string(), ..Default::default() });
        }
        let text = errors.lock().unwrap().clone();
        done(flags(Ev { kind: "exit", text, code, ms, ..Default::default() }));
    });
    Ok(())
}

pub fn stop_all() {
    if let Some(r) = CUR.lock().unwrap().as_ref() {
        if !r.exited.load(Ordering::SeqCst) {
            let _ = r.kill.compare_exchange(K_NONE, K_STOP, Ordering::SeqCst, Ordering::SeqCst);
        }
    }
}

/// عند إغلاق المحرر: لا نترك برنامجًا مترجمًا بعده (رقم عمليتنا فقط).
pub fn kill_now() {
    let cur = CUR.lock().unwrap().clone();
    if let Some(r) = cur {
        r.kill.store(K_STOP, Ordering::SeqCst);
        let pid = r.pid.load(Ordering::SeqCst);
        if pid != 0 {
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                let _ = Command::new("taskkill")
                    .args(["/PID", &pid.to_string(), "/T", "/F"])
                    .creation_flags(0x0800_0000)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        }
    }
}
