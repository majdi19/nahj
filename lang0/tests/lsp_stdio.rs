//! Drives the real `lang0-lsp` binary over stdio (run with `cargo test --features lsp`).
#![cfg(feature = "lsp")]

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use serde_json::{json, Value};

struct Client {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Value>,
    next_id: i64,
}

impl Client {
    fn start() -> Client {
        let mut child = Command::new(env!("CARGO_BIN_EXE_lang0-lsp"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn lang0-lsp");
        let stdin = child.stdin.take().unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let (tx, rx) = channel();
        std::thread::spawn(move || loop {
            let mut len = 0usize;
            loop {
                let mut line = String::new();
                if out.read_line(&mut line).unwrap_or(0) == 0 {
                    return;
                }
                let line = line.trim();
                if line.is_empty() {
                    break;
                }
                if let Some(v) = line.strip_prefix("Content-Length:") {
                    len = v.trim().parse().unwrap();
                }
            }
            let mut buf = vec![0u8; len];
            if out.read_exact(&mut buf).is_err() {
                return;
            }
            let _ = tx.send(serde_json::from_slice(&buf).unwrap());
        });
        Client { child, stdin, rx, next_id: 1 }
    }

    fn send(&mut self, v: Value) {
        let body = v.to_string();
        write!(self.stdin, "Content-Length: {}\r\n\r\n{}", body.len(), body).unwrap();
        self.stdin.flush().unwrap();
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(json!({"jsonrpc":"2.0","method":method,"params":params}));
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}));
        loop {
            let m = self.recv();
            if m.get("id") == Some(&json!(id)) {
                return m["result"].clone();
            }
        }
    }

    fn recv(&mut self) -> Value {
        self.rx.recv_timeout(Duration::from_secs(20)).expect("server answered within 20s")
    }

    fn next_diagnostics(&mut self) -> Value {
        loop {
            let m = self.recv();
            if m["method"] == "textDocument/publishDiagnostics" {
                return m["params"].clone();
            }
        }
    }

    fn open(&mut self, uri: &str, text: &str) -> Value {
        self.notify(
            "textDocument/didOpen",
            json!({"textDocument":{"uri":uri,"languageId":"lang0","version":1,"text":text}}),
        );
        self.next_diagnostics()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// UTF-16 offset of the first occurrence of `needle` in line `line` of `text`.
fn utf16_col(text: &str, line: usize, needle: &str) -> u64 {
    let l = text.split('\n').nth(line).unwrap();
    let byte = l.rfind(needle).unwrap();
    l[..byte].encode_utf16().count() as u64
}

fn init(c: &mut Client) -> Value {
    let r = c.request("initialize", json!({"processId":null,"rootUri":null,"capabilities":{}}));
    c.notify("initialized", json!({}));
    r
}

#[test]
fn diagnostics_have_utf16_ranges_and_arabic_text() {
    let mut c = Client::start();
    let caps = init(&mut c);
    assert_eq!(caps["capabilities"]["hoverProvider"], json!(true));

    // Emoji (2 UTF-16 units, 4 UTF-8 bytes) + Arabic before the broken string on the same line.
    let text = "ليكن س = 1\nاطبع \"😀 أهلا\" و \"مرحبا\n";
    let uri = "file:///t/%D8%AA%D8%AC%D8%B1%D8%A8%D8%A9.l0";
    let p = c.open(uri, text);
    assert_eq!(p["uri"], uri);
    let diags = p["diagnostics"].as_array().unwrap();
    assert!(!diags.is_empty(), "expected a diagnostic, got {p}");
    let d = &diags[0];
    println!("{}", serde_json::to_string_pretty(d).unwrap());
    let msg = d["message"].as_str().unwrap();
    assert!(msg.chars().any(|ch| ('\u{0600}'..='\u{06FF}').contains(&ch)), "Arabic message: {msg}");
    assert_eq!(d["severity"], 1);
    assert_eq!(d["code"], "L007");
    // The unterminated string starts at the second quote on line 1.
    let start = &d["range"]["start"];
    assert_eq!(start["line"], 1);
    assert_eq!(start["character"], utf16_col(text, 1, "\""));
    // Naive char/byte columns would differ: the emoji alone makes it > chars().count().
    let char_col = text.split('\n').nth(1).unwrap().rfind('"').map(|b| text.split('\n').nth(1).unwrap()[..b].chars().count()).unwrap();
    assert_ne!(start["character"], char_col as u64);

    // Fixing the text clears the diagnostics.
    c.notify(
        "textDocument/didChange",
        json!({"textDocument":{"uri":uri,"version":2},"contentChanges":[{"text":"اطبع \"مرحبا\"\n"}]}),
    );
    let p2 = c.next_diagnostics();
    assert_eq!(p2["diagnostics"].as_array().unwrap().len(), 0);

    let _ = c.request("shutdown", json!(null));
    c.notify("exit", json!(null));
    let status = c.child.wait().unwrap();
    assert!(status.success(), "clean exit: {status:?}");
}

#[test]
fn hover_and_completion() {
    let mut c = Client::start();
    init(&mut c);
    let text = "ليكن عمر = 18\nعرّف مربع س\n    أرجع س\nاطبع مربع عمر\n";
    let uri = "file:///t/h.l0";
    let p = c.open(uri, text);
    assert_eq!(p["diagnostics"].as_array().unwrap().len(), 0, "{p}");

    let h = c.request(
        "textDocument/hover",
        json!({"textDocument":{"uri":uri},"position":{"line":0,"character":2}}),
    );
    let v = h["contents"]["value"].as_str().unwrap();
    assert!(v.contains("ليكن") && v.contains("متغيّرًا"), "{v}");

    // Hover over a user-defined name.
    let h2 = c.request(
        "textDocument/hover",
        json!({"textDocument":{"uri":uri},"position":{"line":3,"character":7}}),
    );
    assert!(h2["contents"]["value"].as_str().unwrap().contains("دالة"), "{h2}");

    // Completion: keywords + names defined in the file.
    let items = c.request(
        "textDocument/completion",
        json!({"textDocument":{"uri":uri},"position":{"line":3,"character":0}}),
    );
    let labels: Vec<&str> = items.as_array().unwrap().iter().map(|i| i["label"].as_str().unwrap()).collect();
    for want in ["ليكن", "إذا", "لا يقل عن", "عمر", "مربع"] {
        assert!(labels.contains(&want), "missing {want} in completion");
    }
}

#[test]
fn go_to_definition_here_in_a_parameter_and_in_an_imported_file() {
    let dir = std::env::temp_dir().join(format!("lsp-def-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("مكتبتي.nahj"), "-- مكتبة\nعرّف ضعف ك\n    أرجع ك * 2\n").unwrap();
    let mut c = Client::start();
    let caps = init(&mut c);
    assert_eq!(caps["capabilities"]["definitionProvider"], json!(true));
    let text = "استخدم مكتبتي\nليكن عمر = 18\nعرّف مربع س\n    أرجع س * س\nاطبع مربع عمر\nاطبع ضعف عمر\n";
    let main = dir.join("main.nahj").to_string_lossy().replace('\\', "/");
    let uri = format!("file:///{main}");
    c.open(&uri, text);
    let mut at = |line: usize, needle: &str| {
        c.request(
            "textDocument/definition",
            json!({"textDocument":{"uri":uri},"position":{"line":line,"character":utf16_col(text, line, needle)}}),
        )
    };
    // a variable, a function, a parameter
    assert_eq!(at(4, "عمر")["range"]["start"]["line"], 1);
    assert_eq!(at(4, "مربع")["range"]["start"]["line"], 2);
    let p = at(3, "س");
    assert_eq!(p["range"]["start"], json!({"line":2,"character":10}), "{p}");
    // a function of the imported file
    let other = at(5, "ضعف");
    assert!(other["uri"].as_str().unwrap().ends_with(".nahj"), "{other}");
    assert_ne!(other["uri"], json!(uri));
    assert_eq!(other["range"]["start"]["line"], 1);
    // a keyword has no definition
    assert!(at(1, "ليكن").is_null());
    let _ = std::fs::remove_dir_all(&dir);
}
