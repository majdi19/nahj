// المحرر واجهة ويب (editor/dist) داخل WebView2. التشغيل يتم بمفسّر «نهج» الأصلي (lang0.exe، بلا بايثون؛ مكوّن بايثون الاختياري lang0-python.exe بجانبه يتولاه المفسّر نفسه)
// الموجود بجانب البرنامج: نكتب الكود بملف مؤقت، نشغّله بمدخلاته، ونقتله بعد 10 ثوانٍ أو عند طلب الإيقاف.
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

mod folder;
mod fsio;
mod live;
mod publish;
mod verify;
mod x64;

const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_OUT: usize = 4 * 1024 * 1024; // نقتل البرنامج لو كتب أكثر من هيك (حلقة طباعة لا تنتهي)

static STOP: AtomicBool = AtomicBool::new(false);
static RUN_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct RunOut {
    stdout: String,
    /// آخر سطر JSON من stderr هو التشخيص المهيكل؛ باقي stderr نص عادي
    stderr: String,
    code: Option<i32>,
    timed_out: bool,
    stopped: bool,
    truncated: bool,
    ms: u64,
    /// ما لقينا lang0.exe أو ما قدر يبدأ
    launch_error: Option<String>,
}

#[derive(Serialize)]
struct EngineInfo {
    native: bool,
    path: String,
}

fn bundle_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.parent().map(Path::to_path_buf).unwrap_or_default()
}

pub(crate) fn bundled_tool(name: &str) -> PathBuf {
    let dir = bundle_dir();
    let release = dir.join("محرك").join(name);
    if release.is_file() { release } else { dir.join(name) }
}

fn engine_path() -> PathBuf {
    for name in ["lang0.exe", "nahj.exe"] {
        let candidate = bundled_tool(name);
        if candidate.is_file() {
            return candidate;
        }
    }
    bundled_tool("lang0.exe")
}

/// مجلد python314.dll إن لم يكن على PATH: نضيفه لبيئة المفسّر ليلقاه مكوّن بايثون الاختياري (lang0.exe نفسه ما بيحتاجه).
fn python_dir() -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = vec![];
    if let Ok(p) = std::env::var("NAHJ_PYTHON_DIR").or_else(|_| std::env::var("NOON_PYTHON_DIR")) {
        c.push(p.into());
    }
    if let Ok(l) = std::env::var("LOCALAPPDATA") {
        c.push(Path::new(&l).join("Programs/Python/Python314"));
    }
    c.extend(["C:/Python314".into(), "C:/Program Files/Python314".into()]);
    c.into_iter().find(|d| d.join("python314.dll").exists())
}

fn safe_name(n: &str) -> String {
    let base: String = n.chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control()).collect();
    let base = base.trim().to_string();
    if base.is_empty() {
        "برنامج.nahj".into()
    } else if fsio::SOURCE_EXTS.iter().any(|e| base.strip_suffix(e).is_some_and(|s| s.ends_with('.'))) {
        base
    } else {
        format!("{base}.nahj")
    }
}

fn drain(mut r: impl Read + Send + 'static, total: Arc<AtomicUsize>, big: Arc<AtomicBool>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 16384];
        while let Ok(n) = r.read(&mut chunk) {
            if n == 0 {
                break;
            }
            if total.fetch_add(n, Ordering::Relaxed) + n > MAX_OUT {
                big.store(true, Ordering::Relaxed);
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        buf
    })
}

fn kill_and_reap(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

#[tauri::command(async)]
fn run_program(src: String, stdin: String, name: String) -> RunOut {
    let t0 = Instant::now();
    let mut out = RunOut::default();
    let exe = engine_path();
    if !exe.exists() {
        out.launch_error = Some(format!("المفسّر «{}» غير موجود.", exe.display()));
        return out;
    }
    let id = RUN_ID.fetch_add(1, Ordering::SeqCst) + 1;
    STOP.store(false, Ordering::SeqCst);
    let name = safe_name(&name);
    let dir = std::env::temp_dir().join("nahj-run").join(format!("{}-{id}", std::process::id()));
    if let Err(e) = std::fs::create_dir_all(&dir) {
        out.launch_error = Some(format!("تعذّر تجهيز مجلد التشغيل المؤقت: {e}"));
        return out;
    }
    let file = dir.join(&name);
    if let Err(e) = std::fs::write(&file, src.strip_prefix('\u{FEFF}').unwrap_or(&src)) {
        out.launch_error = Some(format!("تعذّرت كتابة الملف المؤقت: {e}"));
        let _ = std::fs::remove_dir_all(&dir);
        return out;
    }
    let mut cmd = Command::new(&exe);
    cmd.arg("--json")
        .arg("--name")
        .arg(&name)
        .arg(&file)
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .arg("--echo-marked") // أجوبة «اسأل» تظهر بالناتج بعد أسئلتها (بين U+E000 وU+E001 ليلوّنها المحرر)
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1");
    if let Some(py) = python_dir() {
        let old = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = vec![py];
        paths.extend(std::env::split_paths(&old));
        if let Ok(joined) = std::env::join_paths(paths) {
            cmd.env("PATH", joined);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            out.launch_error = Some(format!("تعذّر تشغيل المفسّر: {e}"));
            let _ = std::fs::remove_dir_all(&dir);
            return out;
        }
    };
    if let Some(mut si) = child.stdin.take() {
        std::thread::spawn(move || {
            let _ = si.write_all(stdin.as_bytes());
        });
    }
    let total = Arc::new(AtomicUsize::new(0));
    let big = Arc::new(AtomicBool::new(false));
    let h_out = drain(child.stdout.take().unwrap(), total.clone(), big.clone());
    let h_err = drain(child.stderr.take().unwrap(), total.clone(), big.clone());
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                out.code = st.code();
                break;
            }
            Ok(None) => {}
            Err(_) => break,
        }
        if STOP.swap(false, Ordering::SeqCst) {
            out.stopped = true;
            kill_and_reap(&mut child);
            break;
        }
        if big.load(Ordering::Relaxed) {
            out.truncated = true;
            kill_and_reap(&mut child);
            break;
        }
        if t0.elapsed() > TIMEOUT {
            out.timed_out = true;
            kill_and_reap(&mut child);
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    out.stdout = String::from_utf8_lossy(&h_out.join().unwrap_or_default()).into_owned();
    out.stderr = String::from_utf8_lossy(&h_err.join().unwrap_or_default()).into_owned();
    out.ms = t0.elapsed().as_millis() as u64;
    let _ = std::fs::remove_dir_all(&dir);
    out
}

/// تشغيل حيّ (انظر live.rs): يرجّع فورًا، والناتج يصل أحداث «nahj-run». `id` من الواجهة حتى لا يسبق حدثٌ الجواب.
#[tauri::command]
fn run_start(app: tauri::AppHandle, id: u64, src: String, name: String, limit_ms: u64) -> Result<(), String> {
    let exe = engine_path();
    if !exe.exists() {
        return Err(format!("المفسّر «{}» غير موجود.", exe.display()));
    }
    live::start(app, id, exe, src, safe_name(&name), limit_ms, python_dir())
}

#[tauri::command]
fn run_answer(id: u64, text: String) -> Result<(), String> {
    live::answer(id, &text)
}

#[tauri::command]
fn run_eval(id: u64, src: String) -> Result<(), String> {
    live::eval(id, &src)
}

#[tauri::command]
fn run_alive(id: u64) -> bool {
    live::alive(id)
}

#[tauri::command]
fn run_stop() {
    live::stop_all();
    x64::stop_all();
}

#[tauri::command]
fn stop_program() {
    STOP.store(true, Ordering::SeqCst);
}

#[tauri::command]
fn engine_info() -> EngineInfo {
    let p = engine_path();
    EngineInfo { native: p.exists(), path: p.display().to_string() }
}

#[derive(Serialize)]
struct OpenedFile {
    path: String,
    name: String,
    text: String,
}

#[derive(Serialize)]
struct SavedFile {
    path: String,
    name: String,
}

fn opened(path: &Path) -> Result<OpenedFile, String> {
    Ok(OpenedFile { path: path.display().to_string(), name: fsio::file_name(path), text: fsio::read_text(path)? })
}

/// حوار «فتح»: ملفات نهج (*.nahj، والقديمة *.l0 بتنفتح كمان). يرجّع null إن ألغى المستخدم.
#[tauri::command(async)]
fn open_file_dialog(app: tauri::AppHandle) -> Result<Option<OpenedFile>, String> {
    let picked = app.dialog().file().add_filter("ملفات نهج (*.nahj, *.نهج)", &fsio::SOURCE_EXTS).blocking_pick_file();
    match picked {
        None => Ok(None),
        Some(fp) => opened(&fp.into_path().map_err(|e| e.to_string())?).map(Some),
    }
}

/// حوار «حفظ باسم»: الامتداد الافتراضي `.nahj` (أو `py` لبايثون). يرجّع المسار أو null.
#[tauri::command(async)]
fn save_file_dialog(app: tauri::AppHandle, suggested: String, ext: Option<String>) -> Result<Option<String>, String> {
    let ext = ext.unwrap_or_else(|| "nahj".into());
    let (label, exts): (&str, Vec<&str>) =
        if ext == "py" { ("ملفات بايثون (*.py)", vec!["py"]) } else { ("ملفات نهج (*.nahj, *.نهج)", vec![ext.as_str(), "نهج"]) };
    let name = fsio::with_default_ext(PathBuf::from(safe_file_name(&suggested)), &ext);
    let picked = app.dialog().file().add_filter(label, &exts).set_file_name(name.to_string_lossy()).blocking_save_file();
    match picked {
        None => Ok(None),
        Some(fp) => {
            let p = fsio::with_default_ext(fp.into_path().map_err(|e| e.to_string())?, &ext);
            Ok(Some(p.display().to_string()))
        }
    }
}

fn safe_file_name(n: &str) -> String {
    let s: String = n.chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control()).collect();
    if s.trim().is_empty() { "برنامج.nahj".into() } else { s.trim().to_string() }
}

#[tauri::command]
fn read_text_file(path: String) -> Result<OpenedFile, String> {
    opened(Path::new(&path))
}

#[tauri::command]
fn write_text_file(path: String, text: String) -> Result<SavedFile, String> {
    let p = PathBuf::from(&path);
    fsio::write_text(&p, &text)?;
    Ok(SavedFile { path: p.display().to_string(), name: fsio::file_name(&p) })
}

/// ملف بيستورده البرنامج («انشر»): نصه كما بيقرأه المفسّر (UTF-8، بلا توحيد فواصل الأسطر: CR جوّا نص بيضل CR). ملفات نهج بس.
#[tauri::command]
fn read_module_file(path: String) -> Result<String, String> {
    let p = PathBuf::from(&path);
    if !fsio::is_source_file(&p) || std::fs::metadata(&p).map_err(|e| e.to_string())?.len() > 2 * 1024 * 1024 {
        return Err("ليس ملف نهج".into());
    }
    std::fs::read_to_string(&p).map_err(|e| e.to_string())
}

fn startup_source_path() -> Option<PathBuf> {
    std::env::args_os().skip(1).map(PathBuf::from).find(|path| fsio::is_source_file(path))
}

/// ملف نهج مفتوح من سطر الأوامر أو مستكشف ويندوز.
#[tauri::command]
fn initial_file() -> Result<Option<OpenedFile>, String> {
    startup_source_path().as_deref().map(opened).transpose()
}

/// ملفات نهج وصلت من نسخة ثانية من «مِداد» (نقر مزدوج على ملف والمحرر مفتوح): تنتظر هنا حتى تسحبها الواجهة وتفتحها بنافذتنا.
#[derive(Default)]
struct PendingFiles(Mutex<Vec<PathBuf>>);

/// ملفات النهج بين وسطاء نسخة ثانية. المسار النسبي يُحلّ على مجلد عمل تلك النسخة لا مجلدنا.
fn source_paths_in(args: &[String], cwd: &str) -> Vec<PathBuf> {
    args.iter().skip(1).map(|a| Path::new(cwd).join(a)).filter(|p| fsio::is_source_file(p)).collect()
}

#[derive(Serialize)]
struct OpenedBatch {
    files: Vec<OpenedFile>,
    errors: Vec<String>,
}

/// الواجهة تسحب الملفات المنتظرة (عند الإقلاع وكلما وصلتها إشارة «midad-open-files»). تفرّغ الطابور مرة واحدة.
#[tauri::command]
fn take_opened_files(pending: tauri::State<PendingFiles>) -> OpenedBatch {
    let paths = std::mem::take(&mut *pending.0.lock().unwrap_or_else(|e| e.into_inner()));
    let mut batch = OpenedBatch { files: Vec::new(), errors: Vec::new() };
    for path in paths {
        match opened(&path) {
            Ok(file) => batch.files.push(file),
            Err(e) => batch.errors.push(format!("{}: {e}", fsio::file_name(&path))),
        }
    }
    batch
}

/// نسخة ثانية انطلقت: لا نافذة جديدة. نرفع نافذتنا ونسلّمها الملف.
fn second_instance(app: &tauri::AppHandle, args: Vec<String>, cwd: String) {
    let files = source_paths_in(&args, &cwd);
    if !files.is_empty() {
        if let Some(pending) = app.try_state::<PendingFiles>() {
            pending.0.lock().unwrap_or_else(|e| e.into_inner()).extend(files);
        }
    }
    if let Some(w) = app.get_webview_window("main") {
        // ما زالت مخفية = لم تجهز بعد؛ ستظهر وحدها عند الجاهزية وتسحب الطابور.
        if matches!(w.is_visible(), Ok(true)) {
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
    }
    let _ = app.emit("midad-open-files", ());
}

#[tauri::command]
fn show_start_window(window: tauri::WebviewWindow) -> Result<(), String> {
    if !window.is_visible().map_err(|e| e.to_string())? {
        window.show().map_err(|e| e.to_string())?;
        let _ = window.set_focus();
    }
    Ok(())
}

mod webview2;

/// صفحة تنزيل WebView2 الرسمية من مايكروسوفت.
const WEBVIEW2_URL: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";

/// رسالة ويندوز قبل ما تنفتح أي نافذة (بدونها غياب WebView2 بيموّت المحرر بسكوت، مثلًا بويندوز 10 مع حزمة MSIX).
/// سؤال «نعم/لا»: نعم بيفتح صفحة التنزيل بالمتصفح. لا شبكة ولا تنزيل من عنّا: المستخدم هو اللي بيقرّر.
#[cfg(windows)]
fn missing_webview2_box(text: &str) {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(hwnd: *mut std::ffi::c_void, text: *const u16, caption: *const u16, flags: u32) -> i32;
    }
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(hwnd: *mut std::ffi::c_void, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    // خطأ + «نعم/لا» + محاذاة يمين + قراءة من اليمين. IDYES = 6
    let answer = unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("مِداد").as_ptr(), 0x10 | 0x4 | 0x8_0000 | 0x10_0000) };
    if answer == 6 {
        unsafe { ShellExecuteW(std::ptr::null_mut(), wide("open").as_ptr(), wide(WEBVIEW2_URL).as_ptr(), std::ptr::null(), std::ptr::null(), 1) };
    }
}
#[cfg(not(windows))]
fn missing_webview2_box(text: &str) {
    eprintln!("{text}\n{WEBVIEW2_URL}");
}

pub fn run() {
    // tauri::webview_version = GetAvailableCoreWebView2BrowserVersionString: بيفشل إذا المكوّن مش مثبّت أو خربان.
    // الرابط بين LRE وPDF (202A/202C): بالرسالة اليمين-لليسار بدونهم بتنط «/» الأخيرة لأول السطر.
    // للتجربة بدون ما نشيله: WEBVIEW2_BROWSER_EXECUTABLE_FOLDER لمجلد فاضي بيخلّيه يفشل
    let webview_available = webview2::available();
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--check-webview2")) {
        std::process::exit(if webview_available { 0 } else { 3 });
    }
    if !webview_available {
        missing_webview2_box(&format!(
            "يحتاج «مِداد» إلى مكوّن «WebView2 Runtime» من مايكروسوفت، وتعذّر العثور على نسخة قابلة للتشغيل على هذا الجهاز.\n\n\
             نزّله من صفحة مايكروسوفت الرسمية، ثم افتح المحرر من جديد:\n\u{202A}{WEBVIEW2_URL}\u{202C}\n\n\
             هل تريد فتح صفحة التنزيل الآن؟\n\n\
             (برامج نهج تعمل بدونه من سطر الأوامر: lang0.exe)"
        ));
        std::process::exit(1);
    }
    tauri::Builder::default()
        // أول إضافة: نسخة ثانية (نقر مزدوج على .nahj والمحرر مفتوح) تُسلّم وسطاءها لهذه النسخة وتخرج
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| second_instance(app, args, cwd)))
        .manage(PendingFiles::default())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![run_program, stop_program, run_start, run_answer, run_eval, run_alive, run_stop, x64::x64_info, x64::x64_start, engine_info, open_file_dialog, save_file_dialog, read_text_file, write_text_file, read_module_file, publish::publish_to_desktop, initial_file, take_opened_files, show_start_window, folder::pick_folder, folder::list_folder, folder::open_in_folder, verify::verify_source, verify::verify_stop])
        .setup(|app| {
            if let Some(w) = app.get_webview_window("main") {
                if let Ok(icon) = tauri::image::Image::from_bytes(include_bytes!("../icons/128x128.png")) {
                    let _ = w.set_icon(icon);
                }
                if startup_source_path().is_some() {
                    // افتح النافذة حتى لو تعذّر على الواجهة إرسال إشارة الجاهزية.
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_secs(12));
                        if matches!(w.is_visible(), Ok(false)) {
                            let _ = w.show();
                        }
                    });
                } else {
                    w.show()?;
                }
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("تعذّر تشغيل التطبيق")
        .run(|_app, event| {
            if let tauri::RunEvent::Exit = event {
                live::kill_now(); // لا نترك مفسّرًا يتيمًا بعد الإغلاق
                verify::kill_now();
                x64::kill_now();
            }
        });
}
