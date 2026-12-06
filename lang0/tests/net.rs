//! `اجلب` against a server of our own on this computer (127.0.0.1 or [::1]). No outside address is ever used: every
//! address written here is either local or refused before anything is sent.
use std::process::Command;

/// Runs one program with the built binary; (stdout, stderr).
fn run(name: &str, engine: &str, src: &str) -> (String, String) {
    let d = std::env::temp_dir().join(format!("nahj-net-{}-{name}-{}", std::process::id(), engine.len()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("م.nahj"), src).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_lang0")).args([engine, "--vm-report", "م.nahj"]).current_dir(&d).output().unwrap();
    let _ = std::fs::remove_dir_all(&d);
    (String::from_utf8_lossy(&o.stdout).replace('\r', ""), String::from_utf8_lossy(&o.stderr).into_owned())
}

const ENGINES: [&str; 2] = ["--مفسّر", "--آلة"];

fn program(call: &str) -> String {
    format!("استخدم إنترنت\nحسب {call}\n    حالة نجاح ر\n        اطبع قيمة \"الحالة\" من ر\n        اطبع قيمة \"الجسم\" من ر\n    حالة فشل م\n        اطبع \"فشل: {{م}}\"\n")
}

#[test]
fn without_the_import_the_name_is_unknown() {
    for engine in ENGINES {
        let (_, err) = run("noimport", engine, "اطبع اجلب \"http://127.0.0.1:1/\"\n");
        assert!(err.contains("X001"), "{engine}: {err}");
    }
}

#[cfg(not(windows))]
#[test]
fn elsewhere_it_is_an_arabic_failure() {
    for engine in ENGINES {
        let (out, err) = run("elsewhere", engine, &program("(اجلب \"http://127.0.0.1:1/\")"));
        assert!(out.starts_with("فشل: ") && out.contains("ويندوز"), "{engine}: {out}{err}");
    }
}

#[cfg(windows)]
mod windows {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::time::Duration;

    use super::{program, run, ENGINES};

    /// What the server does with one connection.
    #[derive(Clone, Copy)]
    enum Answer {
        Bytes(&'static [u8]),
        /// says nothing for this many seconds, then closes
        Silent(u64),
        /// sends the headers, then one byte of the body every 300 ms
        Drip,
    }

    /// Serves the answers in order, one connection each; sends what each request was (head and body) back to the test.
    fn serve(l: TcpListener, answers: Vec<Answer>) -> (u16, mpsc::Receiver<String>) {
        let port = l.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for answer in answers {
                let Ok((mut s, _)) = l.accept() else { return };
                let mut r = BufReader::new(s.try_clone().unwrap());
                let (mut head, mut len) = (String::new(), 0);
                loop {
                    let mut line = String::new();
                    if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap_or(0);
                    }
                    head.push_str(&line);
                }
                let mut body = vec![0; len];
                if r.read_exact(&mut body).is_err() {
                    return;
                }
                head.push_str(&String::from_utf8_lossy(&body));
                let _ = tx.send(head);
                match answer {
                    Answer::Bytes(b) => {
                        let _ = s.write_all(b);
                    }
                    Answer::Silent(seconds) => std::thread::sleep(Duration::from_secs(seconds)),
                    Answer::Drip => {
                        let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 40\r\nConnection: close\r\n\r\n");
                        for _ in 0..40 {
                            std::thread::sleep(Duration::from_millis(300));
                            if s.write_all(b"a").is_err() {
                                break;
                            }
                        }
                    }
                }
            }
        });
        (port, rx)
    }

    fn server(answers: Vec<Answer>) -> (u16, mpsc::Receiver<String>) {
        serve(TcpListener::bind("127.0.0.1:0").unwrap(), answers)
    }

    fn got(seen: &mpsc::Receiver<String>) -> String {
        seen.recv_timeout(Duration::from_secs(20)).expect("the server got no request")
    }

    const OK: &[u8] = "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nX-A: 1\r\nX-A: 2\r\nContent-Length: 10\r\nConnection: close\r\n\r\nمرحبا".as_bytes();
    const NOT_FOUND: &[u8] = b"HTTP/1.1 404 Not Found\r\nContent-Length: 2\r\nConnection: close\r\n\r\nno";
    const MOVED: &[u8] = b"HTTP/1.1 302 Found\r\nLocation: /new\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

    /// The program ran, and under `--آلة` it ran in the VM itself (not handed back to the interpreter).
    fn check_engine(engine: &str, err: &str) {
        if engine == "--آلة" {
            assert!(err.contains("native"), "the VM did not run it: {err}");
        }
    }

    #[test]
    fn get_post_and_not_found_on_both_engines() {
        for engine in ENGINES {
            let (port, seen) = server(vec![Answer::Bytes(OK)]);
            let (out, err) = run("get", engine, &program(&format!("(اجلب \"http://127.0.0.1:{port}/ا?س=1\")")));
            assert_eq!(out, "200\nمرحبا\n", "{engine}: {err}");
            check_engine(engine, &err);
            let req = got(&seen);
            assert!(req.starts_with("GET /%D8%A7?%D8%B3=1 HTTP/1.1"), "{req}");

            let (port, seen) = server(vec![Answer::Bytes(NOT_FOUND)]);
            let src = format!(
                "استخدم إنترنت\nليكن خيارات = قاموس \"الطريقة\" هو \"post\" و \"الترويسات\" هو (قاموس \"X-Key\" هو \"k1\") و \"الجسم\" هو (قاموس \"a\" هو 5)\nحسب (اجلب \"http://127.0.0.1:{port}/x\" مع خيارات)\n    حالة نجاح ر\n        اطبع قيمة \"الحالة\" من ر\n        اطبع قيمة \"الجسم\" من ر\n    حالة فشل م\n        اطبع \"فشل: {{م}}\"\n"
            );
            let (out, err) = run("post", engine, &src);
            assert_eq!(out, "404\nno\n", "{engine}: {err}");
            let req = got(&seen);
            assert!(req.starts_with("POST /x HTTP/1.1") && req.contains("X-Key: k1") && req.contains("Content-Type: application/json") && req.ends_with("{\"a\": 5}"), "{req}");
        }
    }

    #[test]
    fn headers_redirects_and_a_text_body() {
        for engine in ENGINES {
            let (port, _seen) = server(vec![Answer::Bytes(OK)]);
            let src = format!("استخدم إنترنت\nليكن رد = اجلب \"http://127.0.0.1:{port}/\" عند الفشل قاموس \"الترويسات\" هو (قاموس \"x-a\" هو \"لا\")\nاطبع قيمة \"x-a\" من (قيمة \"الترويسات\" من رد)\n");
            let (out, err) = run("headers", engine, &src);
            assert_eq!(out, "1, 2\n", "{engine}: {err}");

            let (port, seen) = server(vec![Answer::Bytes(MOVED), Answer::Bytes(OK)]);
            let (out, err) = run("moved", engine, &program(&format!("(اجلب \"http://localhost:{port}/old\")")));
            assert_eq!(out, "200\nمرحبا\n", "{engine}: {err}");
            assert!(got(&seen).starts_with("GET /old "));
            assert!(got(&seen).starts_with("GET /new "));

            // a text body goes as it is, with the caller's own type
            let (port, seen) = server(vec![Answer::Bytes(OK)]);
            let src = program(&format!(
                "(اجلب \"http://127.0.0.1:{port}/\" مع (قاموس \"الطريقة\" هو \"PUT\" و \"الجسم\" هو \"abc\" و \"الترويسات\" هو (قاموس \"Content-Type\" هو \"text/x\")))"
            ));
            let (out, err) = run("put", engine, &src);
            assert_eq!(out, "200\nمرحبا\n", "{engine}: {err}");
            let req = got(&seen);
            assert!(req.starts_with("PUT / ") && req.contains("Content-Type: text/x") && !req.contains("application/json") && req.ends_with("abc"), "{req}");
        }
    }

    #[test]
    fn this_computer_by_its_ipv6_address() {
        // a machine without IPv6 on its loopback has nothing to test here
        let Ok(l) = TcpListener::bind("[::1]:0") else { return };
        let (port, _seen) = serve(l, vec![Answer::Bytes(OK)]);
        let (out, err) = run("v6", "--آلة", &program(&format!("(اجلب \"http://[::1]:{port}/\")")));
        assert_eq!(out, "200\nمرحبا\n", "{err}");
    }

    #[test]
    fn network_failures_are_arabic_failures_not_crashes() {
        // nothing listens there
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let (out, err) = run("closed", "--آلة", &program(&format!("(اجلب \"http://127.0.0.1:{port}/\")")));
        assert!(out.starts_with("فشل: ") && out.contains("تعذّر الاتصال"), "{out}{err}");

        let cases: [(&str, Answer, &str); 5] = [
            ("silent", Answer::Silent(4), "انتهت المهلة"),
            ("drip", Answer::Drip, "انتهت المهلة"),
            ("cut", Answer::Bytes(b"HTTP/1.1 200 OK\r\nContent-Length: 50\r\nConnection: close\r\n\r\nhalf"), "انقطع الاتصال"),
            ("binary", Answer::Bytes(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n\xff\xfe"), "UTF-8"),
            ("garbage", Answer::Bytes(b"this is not HTTP\r\n\r\n"), "فشل: "),
        ];
        for (name, answer, want) in cases {
            let (port, _seen) = server(vec![answer]);
            let src = program(&format!("(اجلب \"http://127.0.0.1:{port}/\" مع (قاموس \"المهلة\" هو 1))"));
            let started = std::time::Instant::now();
            let (out, err) = run(name, "--آلة", &src);
            assert!(out.starts_with("فشل: ") && out.contains(want), "{name}: {out}{err}");
            assert!(started.elapsed() < Duration::from_secs(10), "{name}: the time limit did not hold");
        }
    }

    #[test]
    fn wrong_requests_are_refused_before_anything_is_sent() {
        for engine in ENGINES {
            for (bad, want) in [
                ("(اجلب \"ملف\")", "العنوان «ملف» غير صالح"),
                ("(اجلب \"ftp://127.0.0.1/\")", "العنوان «ftp://127.0.0.1/» غير صالح"),
                ("(اجلب \"http://a:b@127.0.0.1/\")", "كلمة السر"),
                ("(اجلب \"http://127.0.0.1:1/\" مع (قاموس \"شي\" هو 1))", "الخيار «شي» غير معروف"),
                ("(اجلب \"http://127.0.0.1:1/\" مع (قاموس \"المهلة\" هو 0))", "المهلة"),
                ("(اجلب \"http://127.0.0.1:1/\" مع (قاموس \"الطريقة\" هو \"G T\"))", "الطريقة"),
                ("(اجلب \"http://127.0.0.1:1/\" مع (قاموس \"الترويسات\" هو (قاموس \"a:b\" هو \"1\")))", "ترويسة"),
            ] {
                let (out, err) = run("bad", engine, &program(bad));
                assert!(out.starts_with("فشل: ") && out.contains(want), "{engine} {bad}: {out}{err}");
            }
            // a wrong kind of value is a mistake in the program: a diagnostic, not a failure
            for bad in ["(اجلب 5)", "(اجلب \"http://127.0.0.1:1/\" مع 5)"] {
                let (_, err) = run("kind", engine, &program(bad));
                assert!(err.contains("X002"), "{engine} {bad}: {err}");
            }
        }
    }
}
