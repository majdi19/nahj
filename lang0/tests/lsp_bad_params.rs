//! انحدار: معطيات طلب أو إشعار غير صالحة لا توقف خادم اللغة (يرد InvalidParams ويكمل).
//! (شغّله بـ `cargo test --features lsp`)
#![cfg(feature = "lsp")]

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};

use serde_json::{json, Value};

fn frame(v: Value) -> Vec<u8> {
    let body = v.to_string();
    format!("Content-Length: {}\r\n\r\n{}", body.len(), body).into_bytes()
}

fn read_msg(out: &mut impl BufRead) -> Option<Value> {
    let mut len = 0usize;
    loop {
        let mut line = String::new();
        if out.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim();
        if line.is_empty() {
            break;
        }
        if let Some(v) = line.strip_prefix("Content-Length:") {
            len = v.trim().parse().ok()?;
        }
    }
    let mut buf = vec![0u8; len];
    out.read_exact(&mut buf).ok()?;
    serde_json::from_slice(&buf).ok()
}

#[test]
fn bad_params_do_not_kill_the_server() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_lang0-lsp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut send = |v: Value| {
        stdin.write_all(&frame(v)).unwrap();
        stdin.flush().unwrap();
    };
    send(json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"processId":null,"rootUri":null,"capabilities":{}}}));
    assert_eq!(read_msg(&mut out).unwrap()["id"], 1);
    send(json!({"jsonrpc":"2.0","method":"initialized","params":{}}));
    // إشعار بحقل من نوع خاطئ، ثم طلب بمعطيات ناقصة
    send(json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":5,"contentChanges":"x"}}));
    send(json!({"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{}}));
    let r = read_msg(&mut out).expect("الخادم ما زال حيًا");
    assert_eq!(r["id"], 2);
    assert_eq!(r["error"]["code"], -32602, "{r}");
    // وما زال يخدم الطلبات السليمة بعدها
    send(json!({"jsonrpc":"2.0","id":3,"method":"textDocument/completion","params":{"textDocument":{"uri":"file:///x.l0"},"position":{"line":0,"character":0}}}));
    let r = read_msg(&mut out).expect("الخادم ما زال حيًا");
    assert_eq!(r["id"], 3);
    assert!(r["result"].is_array(), "{r}");
    let _ = child.kill();
    let _ = child.wait();
}
