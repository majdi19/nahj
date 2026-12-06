//! «تحقق» (أمر المحرر «تحقّق» و«العرض»): بيشغّل «lang0 verify» على نسخة مؤقتة من نص المحرر ويرجّع ناتجه كما هو.
//! بلا shell، ووسيط المستخدم الوحيد هو محتوى الملف (اسم الملف والأمر ثابتين). فيه مهلة، وإلغاء بيقتل العملية وZ3 معها.
//! Z3 بيدوّر عليه المفسّر نفسه (NAHJ_Z3، ثم جنبه، ثم PATH): رمز الخروج 2 = ما لقيه.
//! للشيل (لما ينشالوا الاثنين): احذف الملف، وسطر `mod verify` والأمرين وسطر `kill_now` بـlib.rs.

use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

const TIMEOUT: Duration = Duration::from_secs(60);
const FILE: &str = "برنامج.nahj";

static RUNS: AtomicU64 = AtomicU64::new(0);
/// كل فحص رقمه أصغر أو يساوي هاد: ملغى
static CANCELLED: AtomicU64 = AtomicU64::new(0);
/// أرقام العمليات الشغّالة (حتى إغلاق التطبيق ما يترك إشي وراه)
static PIDS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VerifyOut {
    stdout: String,
    stderr: String,
    code: Option<i32>,
    timed_out: bool,
    stopped: bool,
    launch_error: Option<String>,
    ms: u64,
}

#[tauri::command(async)]
pub fn verify_source(src: String) -> VerifyOut {
    let t0 = Instant::now();
    let id = RUNS.fetch_add(1, Ordering::SeqCst) + 1;
    let mut out = VerifyOut::default();
    let exe = super::engine_path();
    if !exe.exists() {
        out.launch_error = Some("المفسّر غير موجود بجانب المحرر.".into());
        return out;
    }
    let dir = std::env::temp_dir().join("nahj-verify").join(format!("{}-{id}", std::process::id()));
    if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join(FILE), src.strip_prefix('\u{FEFF}').unwrap_or(&src))) {
        out.launch_error = Some(format!("تعذّر تجهيز الملف المؤقت: {e}"));
        let _ = std::fs::remove_dir_all(&dir);
        return out;
    }
    let mut cmd = Command::new(&exe);
    cmd.arg("verify").arg(FILE).current_dir(&dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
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
    let pid = child.id();
    PIDS.lock().unwrap().push(pid);
    let total = Arc::new(AtomicUsize::new(0));
    let big = Arc::new(AtomicBool::new(false));
    let h_out = super::drain(child.stdout.take().unwrap(), total.clone(), big.clone());
    let h_err = super::drain(child.stderr.take().unwrap(), total, big.clone());
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                out.code = st.code();
                break;
            }
            Ok(None) => {}
            Err(_) => break,
        }
        out.stopped = CANCELLED.load(Ordering::SeqCst) >= id;
        out.timed_out = t0.elapsed() > TIMEOUT;
        if out.stopped || out.timed_out || big.load(Ordering::Relaxed) {
            super::live::kill_tree(pid, &mut child); // المفسّر وZ3 ابنه
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    PIDS.lock().unwrap().retain(|p| *p != pid);
    out.stdout = String::from_utf8_lossy(&h_out.join().unwrap_or_default()).into_owned();
    out.stderr = String::from_utf8_lossy(&h_err.join().unwrap_or_default()).into_owned();
    out.ms = t0.elapsed().as_millis() as u64;
    let _ = std::fs::remove_dir_all(&dir);
    out
}

/// يلغي كل فحص بدأ لهلأ
#[tauri::command]
pub fn verify_stop() {
    CANCELLED.store(RUNS.load(Ordering::SeqCst), Ordering::SeqCst);
}

/// عند إغلاق التطبيق: خيط الفحص ما رح يلحق، فبنقتل من هون
pub fn kill_now() {
    verify_stop();
    for pid in PIDS.lock().unwrap().drain(..) {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = Command::new("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).creation_flags(0x0800_0000).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
        #[cfg(not(windows))]
        let _ = pid;
    }
}
