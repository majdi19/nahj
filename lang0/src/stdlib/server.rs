//! `استخدم خادم`: a small web server over `std::net`. Native builds only (not in the wasm core).
//!
//! `اخدم مسارات على 8080 [من "مجلد"]`: `مسارات` is a dictionary from "/path" or "METHOD /path" ("*" = anything else)
//! to a function of one parameter. It listens on 127.0.0.1 only, one request at a time.
//!
//! Shapes (shared with the HTTP client): a request is {"الطريقة", "المسار", "الاستعلام", "الترويسات", "الجسم"};
//! a response is {"الحالة", "الترويسات", "الجسم"}, and "جيسون" (any value) instead of "الجسم" for JSON.
//! A handler that returns a text answers 200 with that text.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{bad_arg, nlib, sig};
use crate::interp::{Ctl, Interp, R};
use crate::seq::Dict;
use crate::span::Span;
use crate::value::*;

pub static SERVER_FNS: &[BuiltinFn] = &[BuiltinFn { name: w!(lib.server.serve), f: f_serve }];

const MAX_HEAD: u64 = 16 * 1024;
const MAX_BODY: usize = 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(5);

const K_METHOD: &str = "الطريقة";
const K_PATH: &str = "المسار";
const K_QUERY: &str = "الاستعلام";
const K_HEADERS: &str = "الترويسات";
const K_BODY: &str = "الجسم";
const K_STATUS: &str = "الحالة";
const K_JSON: &str = "جيسون";

struct Request {
    method: String,
    path: String,
    query: Vec<(String, String)>,
    headers: Vec<(String, String)>,
    body: String,
}

struct Response {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

fn plain(status: u16, text: &str) -> Response {
    Response { status, headers: vec![("content-type".into(), "text/plain; charset=utf-8".into())], body: text.as_bytes().to_vec() }
}

fn f_serve(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    let name = w!(lib.server.serve);
    sig(name, &a, (1, 1), &[(wn!(kw.on), true), (wn!(kw.from), false)], span)?;
    let routes = match &a.pos[0] {
        Value::Dict(d) => d.clone(),
        other => return Err(bad_arg(name, span, other, "قاموس مسارات")),
    };
    for (k, v) in routes.iter() {
        if !matches!(k, Key::Str(_)) || !matches!(v, Value::Func(_) | Value::Builtin(_)) {
            return Err(it.x020(span, "يجب أن يكون كل مسار نصًا (مثل \"/\" أو \"POST /x\") وقيمته دالة.").into());
        }
    }
    let port = match a.prep(wn!(kw.on)) {
        Some(Value::Int(p)) if (0..=65535).contains(p) => *p as u16,
        _ => return Err(it.x020(span, "يجب أن يكون المنفذ عددًا صحيحًا من 0 إلى 65535 (0 = أي منفذ متاح).").into()),
    };
    let folder = match a.prep(wn!(kw.from)) {
        None => None,
        Some(Value::Str(s)) => match it.main_dir.join(&**s).canonicalize() {
            Ok(p) if p.is_dir() => Some(p),
            _ => return Err(it.x020(span, &format!("لم يُعثر على مجلد الملفات «{}».", &**s)).into()),
        },
        Some(other) => return Err(bad_arg(name, span, other, "مجلد (نص)")),
    };
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            return Err(it.x020(span, &format!("المنفذ {port} مشغول ببرنامج آخر. اختر منفذًا آخر.")).into())
        }
        Err(_) => return Err(it.x020(span, &format!("تعذّر فتح المنفذ {port}.")).into()),
    };
    let port = listener.local_addr().map_or(port, |a| a.port());
    let _ = writeln!(it.io.out, "الخادم شغّال على http://127.0.0.1:{port} (للإيقاف: Ctrl+C)");
    let _ = it.io.out.flush();
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        let _ = stream.set_read_timeout(Some(TIMEOUT));
        let _ = stream.set_write_timeout(Some(TIMEOUT));
        let (response, head_only) = match read_request(&stream) {
            Ok(req) => {
                let head = req.method == "HEAD";
                (answer(it, &routes, folder.as_deref(), &req, span)?, head)
            }
            // a connection that sent nothing (a browser's spare one) gets no answer
            Err(0) => continue,
            Err(status) => (plain(status, "تعذّرت قراءة الطلب لأنه غير صحيح الصياغة أو لأنه أكبر من الحجم المسموح. أرسل طلبًا بصياغة صحيحة وبحجم أصغر."), false),
        };
        send(&mut stream, &response, head_only);
        // what the handler printed shows now, not when the server stops
        let _ = it.io.out.flush();
    }
    Ok(Value::Unit)
}

/// One request. `Err(0)`: nothing arrived; `Err(status)`: answer with that status.
fn read_request(stream: &TcpStream) -> Result<Request, u16> {
    let mut reader = BufReader::new(stream);
    let mut head = (&mut reader).take(MAX_HEAD);
    let mut line = String::new();
    match head.read_line(&mut line) {
        Ok(0) | Err(_) => return Err(0),
        Ok(_) => {}
    }
    let mut parts = line.split_whitespace();
    let (Some(method), Some(target), Some(version)) = (parts.next(), parts.next(), parts.next()) else { return Err(400) };
    if !version.starts_with("HTTP/1.") || !target.starts_with('/') {
        return Err(400);
    }
    let (method, target) = (method.to_string(), target.to_string());
    let mut headers: Vec<(String, String)> = Vec::new();
    loop {
        let mut h = String::new();
        match head.read_line(&mut h) {
            // cut by the size limit, or by the peer
            Ok(0) | Err(_) => return Err(400),
            Ok(_) => {}
        }
        let h = h.trim_end_matches(['\r', '\n']);
        if h.is_empty() {
            break;
        }
        let Some((n, v)) = h.split_once(':') else { return Err(400) };
        headers.push((n.trim().to_ascii_lowercase(), v.trim().to_string()));
    }
    let header = |n: &str| headers.iter().find(|(k, _)| k == n).map(|(_, v)| v.as_str());
    if header("transfer-encoding").is_some() {
        return Err(411);
    }
    let length = match header("content-length") {
        None => 0,
        Some(v) => v.parse::<usize>().map_err(|_| 400u16)?,
    };
    if length > MAX_BODY {
        return Err(413);
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).map_err(|_| 400u16)?;
    let body = String::from_utf8(body).map_err(|_| 400u16)?;
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let path = decode(path, false).ok_or(400u16)?;
    let mut pairs = Vec::new();
    for part in query.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = part.split_once('=').unwrap_or((part, ""));
        pairs.push((decode(k, true).ok_or(400u16)?, decode(v, true).ok_or(400u16)?));
    }
    Ok(Request { method, path, query: pairs, headers, body })
}

/// Percent decoding to UTF-8 (`plus`: a `+` is a space, as in a query).
fn decode(s: &str, plus: bool) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => {
                let hex = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 2;
            }
            b'+' if plus => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8(out).ok()
}

fn text_dict(pairs: &[(String, String)]) -> Value {
    let mut d = Dict::default();
    for (k, v) in pairs {
        d.insert(Key::Str(k.as_str().into()), Value::str(v));
    }
    Value::Dict(std::rc::Rc::new(d))
}

fn request_value(r: &Request) -> Value {
    let mut d = Dict::default();
    for (k, v) in [
        (K_METHOD, Value::str(&r.method)),
        (K_PATH, Value::str(&r.path)),
        (K_QUERY, text_dict(&r.query)),
        (K_HEADERS, text_dict(&r.headers)),
        (K_BODY, Value::str(&r.body)),
    ] {
        d.insert(Key::Str(k.into()), v);
    }
    Value::Dict(std::rc::Rc::new(d))
}

fn answer(it: &mut Interp<'_>, routes: &Dict, folder: Option<&Path>, req: &Request, span: Span) -> R<Response> {
    let method = if req.method == "HEAD" { "GET" } else { &req.method };
    let find = |k: &str| routes.get(&Key::Str(k.into())).cloned();
    let reading = method == "GET";
    // "METHOD /path", then "/path" (reading only), then a file, then "*"
    let handler = find(&format!("{method} {}", req.path)).or_else(|| if reading { find(&req.path) } else { None });
    if handler.is_none() && reading {
        if let Some(r) = folder.and_then(|f| file(f, &req.path)) {
            return Ok(r);
        }
    }
    let Some(handler) = handler.or_else(|| find("*")) else {
        let known = routes.keys().any(|k| matches!(k, Key::Str(s) if s.split_once(' ').map_or(&**s, |x| x.1) == req.path));
        return Ok(if known { plain(405, "هذا المسار لا يقبل نوع الطلب الذي وصله. أرسل الطلب بالنوع الذي يقبله هذا المسار، أو غيّر تعريف المسار ليقبل هذا النوع.") } else { plain(404, "الصفحة غير موجودة") });
    };
    match it.call_fn_values(&handler, vec![request_value(req)], span) {
        Ok(v) => Ok(match response_of(&v) {
            Ok(r) => r,
            Err(why) => {
                eprintln!("{} {}: {why}", req.method, req.path);
                plain(500, "خطأ داخلي بالخادم")
            }
        }),
        // an error in one handler answers 500 and the server goes on
        Err(Ctl::Err(d)) => {
            let _ = it.io.out.flush();
            eprint!("{}", crate::diag::render(std::slice::from_ref(&*d), it.sm));
            Ok(plain(500, "خطأ داخلي بالخادم"))
        }
        Err(other) => Err(other),
    }
}

fn response_of(v: &Value) -> Result<Response, String> {
    let d = match v {
        Value::Str(s) => return Ok(plain(200, s)),
        Value::Dict(d) => d,
        other => return Err(format!("يجب أن تعيد دالة المسار نصًا أو قاموس رد. أعادت {}.", other.type_name())),
    };
    for (k, _) in d.iter() {
        if !matches!(k, Key::Str(s) if [K_STATUS, K_HEADERS, K_BODY, K_JSON].contains(&&**s)) {
            return Err(format!("مفاتيح قاموس الرد هي «{K_STATUS}» و«{K_HEADERS}» و«{K_BODY}» أو «{K_JSON}» فقط."));
        }
    }
    let get = |k: &str| d.get(&Key::Str(k.into()));
    let status = match get(K_STATUS) {
        None => 200,
        Some(Value::Int(s)) if (100..=599).contains(s) => *s as u16,
        Some(_) => return Err(format!("يجب أن تكون «{K_STATUS}» عددًا من 100 إلى 599.")),
    };
    let mut headers = Vec::new();
    match get(K_HEADERS) {
        None => {}
        Some(Value::Dict(h)) => {
            for (k, v) in h.iter() {
                let (Key::Str(k), Value::Str(v)) = (k, v) else { return Err("الترويسات غير صحيحة: يجب أن يكون اسم كل ترويسة وقيمتها نصين. اجعل كل اسم وكل قيمة في القاموس نصًا بين علامتي اقتباس.".into()) };
                if k.is_empty() || !k.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') || v.contains(['\r', '\n', '\0']) {
                    return Err(format!("الترويسة «{}» مكتوبة بصورة خاطئة. اكتب اسم الترويسة ثم قيمتها بلا رموز غريبة أو أسطر جديدة.", &**k));
                }
                let name = k.to_ascii_lowercase();
                if name != "content-length" && name != "connection" {
                    headers.push((name, v.to_string()));
                }
            }
        }
        Some(_) => return Err(format!("يجب أن تكون «{K_HEADERS}» قاموسًا.")),
    }
    let (body, kind) = match (get(K_BODY), get(K_JSON)) {
        (Some(_), Some(_)) => return Err(format!("استعمل أحد المفتاحين «{K_BODY}» أو «{K_JSON}».")),
        (None, Some(v)) => (nlib::to_json(v)?.into_bytes(), "application/json; charset=utf-8"),
        (Some(Value::Str(s)), None) => (s.as_bytes().to_vec(), "text/plain; charset=utf-8"),
        (Some(_), None) => return Err(format!("يجب أن يكون «{K_BODY}» نصًا.")),
        (None, None) => (Vec::new(), "text/plain; charset=utf-8"),
    };
    if !headers.iter().any(|(k, _)| k == "content-type") {
        headers.push(("content-type".into(), kind.into()));
    }
    Ok(Response { status, headers, body })
}

/// A file under `root` (a folder answers with its `index.html`). Nothing outside the folder can be reached.
fn file(root: &Path, url: &str) -> Option<Response> {
    let mut path: PathBuf = root.to_path_buf();
    for part in url.split('/').filter(|p| !p.is_empty()) {
        if part.starts_with('.') || part.contains(['\\', ':', '\0']) {
            return None;
        }
        path.push(part);
    }
    if path.is_dir() {
        path.push("index.html");
    }
    // a link inside the folder may point outside it
    let real = path.canonicalize().ok().filter(|p| p.starts_with(root) && p.is_file())?;
    let body = std::fs::read(&real).ok()?;
    let ext = real.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let kind = match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    };
    Some(Response { status: 200, headers: vec![("content-type".into(), kind.into())], body })
}

fn send(stream: &mut TcpStream, r: &Response, head_only: bool) {
    let reason = match r.status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        411 => "Length Required",
        413 => "Content Too Large",
        500 => "Internal Server Error",
        _ => "",
    };
    let mut head = format!("HTTP/1.1 {} {reason}\r\n", r.status);
    for (k, v) in &r.headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str(&format!("content-length: {}\r\nconnection: close\r\n\r\n", r.body.len()));
    // the peer may be gone: nothing to do about it
    let _ = stream.write_all(head.as_bytes());
    if !head_only {
        let _ = stream.write_all(&r.body);
    }
    let _ = stream.flush();
    let _ = stream.shutdown(std::net::Shutdown::Write);
    // drain what the peer still sends, so closing does not reset the connection under the answer
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    let mut rest = [0u8; 1024];
    let mut left = MAX_BODY;
    while let Ok(n) = stream.read(&mut rest) {
        if n == 0 || n >= left {
            break;
        }
        left -= n;
    }
}
