//! `استخدم خادم`: a real server process on 127.0.0.1 (port 0), real requests, then the process is killed.
//! Both engines (the tree interpreter and the VM).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

const PROGRAM: &str = r#"استخدم خادم

عرّف الرئيسية طلب
    أرجع "أهلا من نهج"

عرّف سلام طلب
    ليكن استعلام = قيمة "الاستعلام" من طلب
    ليكن اسم = قيمة "الاسم" من استعلام
    أرجع "أهلا يا {اسم}"

عرّف بيانات طلب
    ليكن البيانات = قاموس "العدد" هو 3 و "الأسماء" هو "ليلى"
    أرجع قاموس "جيسون" هو البيانات

عرّف سجل طلب
    ليكن جسم = قيمة "الجسم" من طلب
    ليكن ترويسات = قاموس "X-Nahj" هو "yes"
    أرجع قاموس
        "الحالة" هو 201
        "الترويسات" هو ترويسات
        "الجسم" هو "وصل: {جسم}"

عرّف خربان طلب
    ليكن ق = قائمة 1
    أرجع عنصر 5 من ق

عرّف رقمي طلب
    أرجع 5

عرّف اطبعها طلب
    ليكن م = قيمة "الطريقة" من طلب
    ليكن س = قيمة "المسار" من طلب
    اطبع "وصلني {م} {س}"
    أرجع "تمام"

ليكن مسارات = قاموس
    "/" هو الرئيسية
    "/سلام" هو سلام
    "/data" هو بيانات
    "POST /log" هو سجل
    "/boom" هو خربان
    "/bad" هو رقمي
    "/seen" هو اطبعها
اخدم مسارات على 0 من "site"
"#;

struct Server {
    child: Child,
    port: u16,
    out: BufReader<std::process::ChildStdout>,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn setup(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nahj-web-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("site/sub")).unwrap();
    std::fs::write(dir.join("secret.txt"), "سر").unwrap();
    std::fs::write(dir.join("site/page.html"), "<p>صفحة</p>").unwrap();
    std::fs::write(dir.join("site/.hidden"), "مخفي").unwrap();
    std::fs::write(dir.join("site/sub/index.html"), "<p>فهرس</p>").unwrap();
    dir
}

fn start(dir: &Path, program: &str, flags: &[&str]) -> Server {
    let file = dir.join("server.nahj");
    std::fs::write(&file, program).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_lang0"))
        .args(flags)
        .arg(&file)
        .env_remove("LANG0_NATIVE")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    out.read_line(&mut line).unwrap();
    let port = line
        .split("127.0.0.1:")
        .nth(1)
        .and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next())
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| panic!("no port in {line:?}"));
    Server { child, port, out }
}

fn raw(port: u16, request: &[u8]) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    s.write_all(request).unwrap();
    let mut answer = Vec::new();
    s.read_to_end(&mut answer).unwrap();
    String::from_utf8_lossy(&answer).into_owned()
}

fn get(port: u16, path: &str) -> (u16, String, String) {
    send(port, "GET", path, "")
}

fn send(port: u16, method: &str, path: &str, body: &str) -> (u16, String, String) {
    let a = raw(port, format!("{method} {path} HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes());
    let (head, body) = a.split_once("\r\n\r\n").unwrap_or_else(|| panic!("no head in {a:?}"));
    let status = head.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, head.to_ascii_lowercase(), body.to_string())
}

fn check(flags: &[&str], name: &str) {
    let dir = setup(name);
    let mut s = start(&dir, PROGRAM, flags);
    let p = s.port;

    let (code, head, body) = get(p, "/");
    assert_eq!((code, body.as_str()), (200, "أهلا من نهج"));
    assert!(head.contains("content-type: text/plain; charset=utf-8"), "{head}");

    // an Arabic path and query, percent encoded as a browser sends them
    let (code, _, body) = get(p, "/%D8%B3%D9%84%D8%A7%D9%85?%D8%A7%D9%84%D8%A7%D8%B3%D9%85=%D8%B1%D9%8A%D9%85+%D9%82");
    assert_eq!((code, body.as_str()), (200, "أهلا يا ريم ق"));

    let (code, head, body) = get(p, "/data");
    assert_eq!(code, 200);
    assert!(head.contains("content-type: application/json"), "{head}");
    assert!(body.contains("\"العدد\": 3") && body.contains("\"ليلى\""), "{body}");

    let (code, head, body) = send(p, "POST", "/log", "مرحبا");
    assert_eq!((code, body.as_str()), (201, "وصل: مرحبا"));
    assert!(head.contains("x-nahj: yes"), "{head}");
    assert_eq!(get(p, "/log").0, 405);
    assert_eq!(send(p, "POST", "/", "").0, 405);

    // errors answer 500 and the server goes on
    assert_eq!(get(p, "/boom").0, 500);
    assert_eq!(get(p, "/bad").0, 500);
    assert_eq!(get(p, "/boom").0, 500);
    assert_eq!(get(p, "/").0, 200);

    // static files, and nothing outside the folder
    let (code, head, body) = get(p, "/page.html");
    assert_eq!((code, body.as_str()), (200, "<p>صفحة</p>"));
    assert!(head.contains("content-type: text/html"), "{head}");
    assert_eq!(get(p, "/sub").2, "<p>فهرس</p>");
    for bad in ["/../secret.txt", "/%2e%2e/secret.txt", "/sub/../../secret.txt", "/..%5Csecret.txt", "/.hidden", "/C:/Windows/win.ini", "/nothing"] {
        assert_eq!(get(p, bad).0, 404, "{bad}");
    }

    let head_answer = raw(p, b"HEAD / HTTP/1.1\r\n\r\n");
    assert!(head_answer.starts_with("HTTP/1.1 200") && head_answer.ends_with("\r\n\r\n"), "{head_answer:?}");

    // broken or too large requests
    assert!(raw(p, b"nonsense\r\n\r\n").starts_with("HTTP/1.1 400"));
    assert!(raw(p, b"POST /log HTTP/1.1\r\nContent-Length: 99999999\r\n\r\n").starts_with("HTTP/1.1 413"));
    assert!(raw(p, b"POST /log HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n").starts_with("HTTP/1.1 411"));
    assert!(raw(p, format!("GET / HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(20_000)).as_bytes()).starts_with("HTTP/1.1 400"));
    // a connection that says nothing does not stop the server
    drop(TcpStream::connect(("127.0.0.1", p)).unwrap());
    assert_eq!(get(p, "/").0, 200);

    // what a handler prints shows while the server runs
    assert_eq!(get(p, "/seen").0, 200);
    let mut line = String::new();
    s.out.read_line(&mut line).unwrap();
    assert!(line.contains("GET /seen"), "{line:?}");

    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn serves_with_the_tree_interpreter() {
    check(&[], "tree");
}

#[test]
fn serves_with_the_vm() {
    check(&["--vm"], "vm");
}

#[test]
fn arabic_errors_before_listening() {
    let dir = setup("errors");
    let taken = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = taken.local_addr().unwrap().port();
    let head = "استخدم خادم\n\nعرّف الرئيسية طلب\n    أرجع \"x\"\n\n";
    for (line, wanted) in [
        (format!("اخدم قاموس \"/\" هو الرئيسية على {port}"), "مشغول"),
        ("اخدم قاموس \"/\" هو الرئيسية على 70000".into(), "المنفذ"),
        ("اخدم قاموس \"/\" هو 5 على 0".into(), "قيمته دالة"),
        ("اخدم قاموس \"/\" هو الرئيسية على 0 من \"ما-في\"".into(), "مجلد الملفات"),
        ("اخدم قائمة 1 على 0".into(), "قاموس"),
    ] {
        let file = dir.join("e.nahj");
        std::fs::write(&file, format!("{head}{line}\n")).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_lang0")).arg(&file).stdin(Stdio::null()).output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && err.contains(wanted), "{line}: {err}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The shipped example (lang0/tests/fixtures/web-task-server), on a free port: page, JSON list, adding, empty body.
#[test]
fn the_arabic_example_serves_page_and_api() {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/web-task-server");
    let dir = setup("example");
    std::fs::create_dir_all(dir.join("موقع")).unwrap();
    std::fs::copy(from.join("موقع/index.html"), dir.join("موقع/index.html")).unwrap();
    let program = std::fs::read_to_string(from.join("خادم.nahj")).unwrap().replace("على 8080", "على 0");
    for flags in [&[][..], &["--vm"][..]] {
        let s = start(&dir, &program, flags);
        let (code, _, body) = get(s.port, "/");
        assert!(code == 200 && body.contains("مهامي"), "{code} {body}");
        let api = "/api/%D9%85%D9%87%D8%A7%D9%85";
        let (code, head, body) = get(s.port, api);
        assert!(code == 200 && head.contains("application/json") && body.contains("المهام"), "{code} {head} {body}");
        let (code, _, body) = send(s.port, "POST", api, "نام بكير");
        assert!(code == 200 && body.contains("نام بكير"), "{code} {body}");
        assert!(get(s.port, api).2.contains("نام بكير"));
        assert_eq!(send(s.port, "POST", api, "").0, 400);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
