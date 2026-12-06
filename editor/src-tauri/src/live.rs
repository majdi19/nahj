//! الوضع الحيّ للتشغيل: مفسّر «نهج» الأصلي كعملية بأنابيب (`lang0 --live --repl`).
//! stdout يُبَثّ للواجهة قطعةً قطعة كأحداث «nahj-run»، والجواب على «اسأل» يُكتب على stdin وقت وصوله.
//!
//! البروتوكول (انظر lang0/src/repl_cli.rs): U+E002 بعد نص كل «اسأل» = البرنامج واقف ينتظر سطرًا،
//! وU+E005 + سطر JSON = تقرير (نهاية التشغيل، أو نتيجة سطر الجلسة). طلب السطر: U+E006 + المصدر (سطر جديد = `\n`).
//! الأحداث: out {text} · ask · ctl {text = JSON} · exit {code, timedOut, stopped, truncated, text = stderr}. وكل حدث فيه ms:
//! زمن الحساب الفعلي بالمللي ثانية (لا يعدّ وقت الانتظار على جواب ولا وقت الخمول).
//! المهلة تُحسب على زمن الحساب فقط: متوقفة وقت الانتظار على «اسأل» وبعد انتهاء التشغيل.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

const MAX_OUT: usize = 4 * 1024 * 1024; // نقتل البرنامج لو كتب أكثر من هيك (حلقة طباعة لا تنتهي)
const ASK: char = '\u{E002}';
const CTL: char = '\u{E005}';
const REQ: char = '\u{E006}';

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Ev {
    pub id: u64,
    pub kind: &'static str,
    pub text: String,
    pub ms: u64,
    pub code: Option<i32>,
    pub timed_out: bool,
    pub stopped: bool,
    pub truncated: bool,
}

struct Clock {
    accum: Duration,
    since: Option<Instant>,
    limit: Duration,
}

impl Clock {
    fn total(&self) -> Duration {
        self.accum + self.since.map(|s| s.elapsed()).unwrap_or_default()
    }
    fn pause(&mut self) {
        if let Some(s) = self.since.take() {
            self.accum += s.elapsed();
        }
    }
    fn resume(&mut self) {
        if self.since.is_none() {
            self.since = Some(Instant::now());
        }
    }
}

const K_NONE: u8 = 0;
const K_STOP: u8 = 1;
const K_TIMEOUT: u8 = 2;
const K_BIG: u8 = 3;

pub struct LiveRun {
    id: u64,
    pid: u32,
    stdin: Mutex<Option<ChildStdin>>,
    clock: Mutex<Clock>,
    kill: AtomicU8,
    exited: AtomicBool,
}

static CUR: Mutex<Option<Arc<LiveRun>>> = Mutex::new(None);

fn current(id: u64) -> Result<Arc<LiveRun>, String> {
    match CUR.lock().unwrap().as_ref() {
        Some(r) if r.id == id && !r.exited.load(Ordering::Relaxed) => Ok(r.clone()),
        _ => Err("انتهت العملية".into()),
    }
}

pub(crate) fn kill_tree(pid: u32, child: &mut Child) {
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
    #[cfg(not(windows))]
    let _ = pid;
    let _ = child.kill();
    let _ = child.wait();
}

/// يفصل stdout إلى نص وعلامات: نص → out، U+E002 → ask، U+E005…\n → ctl.
struct Splitter {
    carry: Vec<u8>,
    text: String,
    ctl: String,
    in_ctl: bool,
}

impl Splitter {
    fn feed(&mut self, bytes: &[u8], mut emit: impl FnMut(&'static str, String)) {
        self.carry.extend_from_slice(bytes);
        let valid = match std::str::from_utf8(&self.carry) {
            Ok(_) => self.carry.len(),
            Err(e) => e.valid_up_to(),
        };
        let chunk: String = String::from_utf8_lossy(&self.carry[..valid]).into_owned();
        self.carry.drain(..valid);
        if self.carry.len() >= 4 {
            self.carry.clear(); // بايتات غير صالحة فعلًا: لا تكملها بايتات لاحقة
        }
        for c in chunk.chars() {
            if self.in_ctl {
                if c == '\n' {
                    emit("ctl", std::mem::take(&mut self.ctl));
                    self.in_ctl = false;
                } else {
                    self.ctl.push(c);
                }
            } else if c == ASK {
                if !self.text.is_empty() {
                    emit("out", std::mem::take(&mut self.text));
                }
                emit("ask", String::new());
            } else if c == CTL {
                if !self.text.is_empty() {
                    emit("out", std::mem::take(&mut self.text));
                }
                self.in_ctl = true;
            } else {
                self.text.push(c);
            }
        }
        if !self.text.is_empty() {
            emit("out", std::mem::take(&mut self.text));
        }
    }
}

pub fn start(app: AppHandle, id: u64, exe: PathBuf, src: String, name: String, limit_ms: u64, python_dir: Option<PathBuf>) -> Result<(), String> {
    stop_all();
    let dir = std::env::temp_dir().join("nahj-run").join(format!("{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("تعذّر تجهيز مجلد التشغيل المؤقت: {e}"))?;
    let file = dir.join(&name);
    std::fs::write(&file, src.strip_prefix('\u{FEFF}').unwrap_or(&src)).map_err(|e| format!("تعذّرت كتابة الملف المؤقت: {e}"))?;
    let mut cmd = Command::new(&exe);
    cmd.arg("--live")
        .arg("--repl")
        .arg("--name")
        .arg(&name)
        .arg(&file)
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1");
    if let Some(py) = python_dir {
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
    let mut child = cmd.spawn().map_err(|e| {
        let _ = std::fs::remove_dir_all(&dir);
        format!("تعذّر تشغيل المفسّر: {e}")
    })?;
    let run = Arc::new(LiveRun {
        id,
        pid: child.id(),
        stdin: Mutex::new(child.stdin.take()),
        clock: Mutex::new(Clock { accum: Duration::ZERO, since: Some(Instant::now()), limit: Duration::from_millis(limit_ms.max(500)) }),
        kill: AtomicU8::new(K_NONE),
        exited: AtomicBool::new(false),
    });
    *CUR.lock().unwrap() = Some(run.clone());

    // stdout: بثّ حيّ
    let mut so = child.stdout.take().unwrap();
    let (r1, a1) = (run.clone(), app.clone());
    let h_out = std::thread::spawn(move || {
        let mut sp = Splitter { carry: vec![], text: String::new(), ctl: String::new(), in_ctl: false };
        let mut buf = [0u8; 16384];
        let mut total = 0usize;
        while let Ok(n) = so.read(&mut buf) {
            if n == 0 {
                break;
            }
            total += n;
            sp.feed(&buf[..n], |kind, text| {
                if kind != "out" {
                    r1.clock.lock().unwrap().pause(); // ask/ctl: توقف الساعة قبل ما يصل الحدث للواجهة
                }
                let ms = r1.clock.lock().unwrap().total().as_millis() as u64;
                let _ = a1.emit("nahj-run", Ev { id, kind, text, ms, ..Default::default() });
            });
            if total > MAX_OUT {
                r1.kill.store(K_BIG, Ordering::SeqCst);
                break;
            }
        }
    });
    // stderr: يتجمّع للنهاية (تتبّعات بايثون وغيرها)
    let mut se = child.stderr.take().unwrap();
    let h_err = std::thread::spawn(move || {
        let mut v = Vec::new();
        let mut buf = [0u8; 8192];
        while let Ok(n) = se.read(&mut buf) {
            if n == 0 {
                break;
            }
            if v.len() < 64 * 1024 {
                v.extend_from_slice(&buf[..n]);
            }
        }
        String::from_utf8_lossy(&v).into_owned()
    });
    // المراقب: المهلة (على زمن الحساب فقط) والإيقاف والخروج
    let r2 = run.clone();
    std::thread::spawn(move || {
        let mut code = None;
        loop {
            match child.try_wait() {
                Ok(Some(st)) => {
                    code = st.code();
                    break;
                }
                Ok(None) => {}
                Err(_) => break,
            }
            if r2.kill.load(Ordering::SeqCst) == K_NONE {
                let c = r2.clock.lock().unwrap();
                if c.since.is_some() && c.total() > c.limit {
                    r2.kill.store(K_TIMEOUT, Ordering::SeqCst);
                }
            }
            if r2.kill.load(Ordering::SeqCst) != K_NONE {
                kill_tree(r2.pid, &mut child);
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        r2.exited.store(true, Ordering::SeqCst);
        drop(r2.stdin.lock().unwrap().take());
        let _ = h_out.join();
        let stderr = h_err.join().unwrap_or_default();
        let k = r2.kill.load(Ordering::SeqCst);
        let ms = r2.clock.lock().unwrap().total().as_millis() as u64;
        let _ = app.emit("nahj-run", Ev { id, kind: "exit", text: stderr, ms, code, timed_out: k == K_TIMEOUT, stopped: k == K_STOP, truncated: k == K_BIG });
        let _ = std::fs::remove_dir_all(&dir);
        let mut cur = CUR.lock().unwrap();
        if cur.as_ref().map(|c| c.id) == Some(id) {
            *cur = None;
        }
    });
    Ok(())
}

pub fn stop_all() {
    if let Some(r) = CUR.lock().unwrap().as_ref() {
        let _ = r.kill.compare_exchange(K_NONE, K_STOP, Ordering::SeqCst, Ordering::SeqCst);
    }
}

fn write_line(r: &LiveRun, line: &str) -> Result<(), String> {
    let mut g = r.stdin.lock().unwrap();
    let si = g.as_mut().ok_or("انتهت العملية")?;
    si.write_all(line.as_bytes()).and_then(|_| si.write_all(b"\n")).and_then(|_| si.flush()).map_err(|e| e.to_string())
}

/// جواب «اسأل»: سطر على stdin، وتستأنف ساعة الحساب.
pub fn answer(id: u64, text: &str) -> Result<(), String> {
    let r = current(id)?;
    let clean: String = text.chars().map(|c| if c == '\n' || c == '\r' { ' ' } else { c }).collect();
    r.clock.lock().unwrap().resume();
    write_line(&r, &clean)
}

/// سطر جلسة (نهج›): المصدر يُرسل بسطر واحد (السطر الجديد `\n` والشرطة `\\`)، وساعة الحساب تبدأ من صفر.
pub fn eval(id: u64, src: &str) -> Result<(), String> {
    let r = current(id)?;
    let esc = src.replace('\\', "\\\\").replace('\r', "").replace('\n', "\\n");
    {
        let mut c = r.clock.lock().unwrap();
        c.accum = Duration::ZERO;
        c.since = Some(Instant::now());
    }
    write_line(&r, &format!("{REQ}{esc}"))
}

pub fn alive(id: u64) -> bool {
    current(id).is_ok()
}

/// عند إغلاق المحرر: نقتل العملية الحيّة فورًا (حلقة لا تنتهي ما تضل يتيمة بعد الإغلاق).
pub fn kill_now() {
    let cur = CUR.lock().unwrap().clone();
    if let Some(r) = cur {
        r.kill.store(K_STOP, Ordering::SeqCst);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = Command::new("taskkill")
                .args(["/PID", &r.pid.to_string(), "/T", "/F"])
                .creation_flags(0x0800_0000)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}
