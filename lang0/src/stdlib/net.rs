//! `استخدم إنترنت`: `اجلب العنوان` (GET), `اجلب العنوان مع خيارات` (any method, headers, body, time limit).
//! The result is a «نتيجة» (read a part with `قيمة "الجسم" من الرد`): success holds the response dictionary (status, headers with small-letter names, body text);
//! a network failure is `فشل` with an Arabic sentence. A 404 or a 500 is a response, not a failure.
//! Transport: WinHTTP (the system's HTTP and TLS: certificates and proxy are Windows'). Elsewhere (the browser build,
//! other systems) the function exists and only answers `فشل` with the reason: none of the code below it is compiled.

use super::sig;
#[cfg(not(windows))]
use crate::interp::Interp;
use crate::interp::R;
use crate::span::Span;
use crate::value::*;

pub static NET_FNS: &[BuiltinFn] = &[BuiltinFn { name: w!(lib.net.fetch), f: f_fetch }];

fn shape(a: &Args, span: Span) -> R<()> {
    sig(w!(lib.net.fetch), a, (1, 1), &[(wn!(kw.with), false)], span)
}

#[cfg(not(windows))]
fn f_fetch(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    shape(&a, span)?;
    let why = if cfg!(target_arch = "wasm32") {
        concat!("«", w!(lib.net.fetch), "» لا تعمل في المتصفح. شغّل البرنامج بنهج على ويندوز")
    } else {
        concat!("«", w!(lib.net.fetch), "» متاحة حاليًا على ويندوز فقط")
    };
    Ok(it.make_failure(why))
}

#[cfg(windows)]
use windows::f_fetch;

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use super::super::{bad_arg, mem, nlib};
    use crate::interp::{Interp, R};
    use crate::seq::Dict;
    use crate::span::Span;
    use crate::value::*;

    // the keys of the options and of the response
    const METHOD: &str = "الطريقة";
    const HEADERS: &str = "الترويسات";
    const BODY: &str = "الجسم";
    const TIMEOUT: &str = "المهلة";
    const STATUS: &str = "الحالة";

    /// Seconds, when the options say nothing.
    const DEFAULT_TIMEOUT: f64 = 30.0;
    /// A response bigger than this is refused.
    const LIMIT: usize = 32 * 1024 * 1024;

    struct Request {
        method: String,
        url: String,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
        seconds: f64,
    }

    struct Response {
        status: u32,
        /// names in small letters; a repeated header is joined with «, »
        headers: Vec<(String, String)>,
        body: Vec<u8>,
    }

    pub(super) fn f_fetch(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
        super::shape(&a, span)?;
        let name = w!(lib.net.fetch);
        let Value::Str(url) = &a.pos[0] else { return Err(bad_arg(name, span, &a.pos[0], "عنوان (نص)")) };
        let mut req = Request { method: "GET".to_string(), url: url.trim().to_string(), headers: vec![], body: vec![], seconds: DEFAULT_TIMEOUT };
        if let Some((_, options)) = a.preps.first() {
            let Value::Dict(d) = options else { return Err(bad_arg(name, span, options, "قاموس خيارات")) };
            if let Err(m) = read_options(it, d, &mut req) {
                return Ok(it.make_failure(&m));
            }
        }
        let response = match send(&req) {
            Ok(r) => r,
            Err(m) => return Ok(it.make_failure(&m)),
        };
        mem::reserve(response.body.len(), span)?;
        let Ok(mut body) = String::from_utf8(response.body) else { return Ok(it.make_failure("الرد الذي وصل ليس نصًا بترميز UTF-8، فقد يكون ملفًا أو صورة. اطلب عنوانًا يرجع نصًا، لا ملفًا أو صورة.")) };
        if body.starts_with('\u{FEFF}') {
            body.remove(0);
        }
        let mut headers = Dict::default();
        for (k, v) in response.headers {
            headers.insert(key(&k), Value::string(v));
        }
        let mut d = Dict::default();
        d.insert(key(STATUS), Value::Int(i64::from(response.status)));
        d.insert(key(HEADERS), Value::Dict(Rc::new(headers)));
        d.insert(key(BODY), Value::string(body));
        Ok(it.wrap_success(Value::Dict(Rc::new(d))))
    }

    fn key(s: &str) -> Key {
        Key::Str(Text::from(s))
    }

    fn read_options(it: &mut Interp<'_>, d: &Dict, req: &mut Request) -> Result<(), String> {
        // the body was a list or a dictionary: it goes as JSON, and says so unless a header already does
        let mut json = false;
        for (k, v) in d.iter() {
            let Key::Str(k) = k else { return Err("في خيارات الطلب مفتاح ليس نصًا، والمفاتيح يجب أن تكون نصوصًا. اكتب كل مفتاح بين علامتي اقتباس.".to_string()) };
            match &**k {
                METHOD => match v {
                    Value::Str(m) if !m.is_empty() && m.bytes().all(|b| b.is_ascii_alphabetic()) => req.method = m.to_ascii_uppercase(),
                    _ => return Err(format!("يجب أن تكون «{METHOD}» نصًا مثل \"GET\" أو \"POST\"")),
                },
                HEADERS => {
                    let Value::Dict(h) = v else { return Err(format!("يجب أن تكون «{HEADERS}» قاموسًا")) };
                    for (k, v) in h.iter() {
                        let (Key::Str(k), Value::Str(v)) = (k, v) else { return Err("في الترويسات اسم أو قيمة ليست نصًا، ويجب أن يكون الاسم والقيمة كلاهما نصّين. اكتب اسم كل ترويسة وقيمتها بين علامتي اقتباس.".to_string()) };
                        if k.is_empty() || k.contains([':', '\r', '\n', '\0']) || v.contains(['\r', '\n', '\0']) {
                            return Err(format!("الترويسة «{}» مكتوبة بصورة خاطئة. اكتب اسم الترويسة ثم قيمتها بلا رموز غريبة أو أسطر جديدة.", k.replace(['\r', '\n', '\0'], " ")));
                        }
                        req.headers.push((k.to_string(), v.to_string()));
                    }
                }
                // a text is sent as it is; a list or a dictionary is sent as JSON
                BODY => match v {
                    Value::Str(s) => req.body = s.as_bytes().to_vec(),
                    Value::Dict(_) | Value::List(_) => {
                        let wrong = || "تعذّر تحويل الجسم إلى نص يفهمه الخادم. أرسل نصًا أو قائمة أو قاموسًا فيه نصوص وأرقام فقط.".to_string();
                        let Some(nlib::Item::F(dumps)) = nlib::lookup("json", "dumps") else { return Err(wrong()) };
                        let Value::Str(text) = dumps(it, std::slice::from_ref(v))? else { return Err(wrong()) };
                        req.body = text.as_bytes().to_vec();
                        json = true;
                    }
                    _ => return Err(format!("يجب أن يكون «{BODY}» نصًا أو قائمة أو قاموسًا (تُرسل بترميز JSON)")),
                },
                TIMEOUT => {
                    let seconds = match v {
                        Value::Int(i) => *i as f64,
                        Value::Float(f) => *f,
                        _ => 0.0,
                    };
                    if !(seconds > 0.0 && seconds <= 600.0) {
                        return Err(format!("يجب أن يكون «{TIMEOUT}» عدد ثوانٍ أكبر من صفر وحتى 600"));
                    }
                    req.seconds = seconds;
                }
                other => return Err(format!("الخيار «{other}» غير معروف. الخيارات: {METHOD}، {HEADERS}، {BODY}، {TIMEOUT}")),
            }
        }
        if json && !req.headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("content-type")) {
            req.headers.push(("Content-Type".to_string(), "application/json; charset=utf-8".to_string()));
        }
        Ok(())
    }

    type Handle = *mut c_void;

    #[link(name = "winhttp")]
    extern "system" {
        fn WinHttpOpen(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> Handle;
        fn WinHttpConnect(session: Handle, server: *const u16, port: u16, reserved: u32) -> Handle;
        fn WinHttpOpenRequest(connect: Handle, verb: *const u16, path: *const u16, version: *const u16, referrer: *const u16, accept: *const *const u16, flags: u32) -> Handle;
        fn WinHttpSetTimeouts(h: Handle, resolve: i32, connect: i32, send: i32, receive: i32) -> i32;
        fn WinHttpSetOption(h: Handle, option: u32, buffer: *const c_void, len: u32) -> i32;
        fn WinHttpSendRequest(h: Handle, headers: *const u16, headers_len: u32, body: *const c_void, body_len: u32, total: u32, context: usize) -> i32;
        fn WinHttpReceiveResponse(h: Handle, reserved: *mut c_void) -> i32;
        fn WinHttpQueryHeaders(h: Handle, info: u32, name: *const u16, buffer: *mut c_void, len: *mut u32, index: *mut u32) -> i32;
        fn WinHttpQueryDataAvailable(h: Handle, available: *mut u32) -> i32;
        fn WinHttpReadData(h: Handle, buffer: *mut c_void, len: u32, read: *mut u32) -> i32;
        fn WinHttpCloseHandle(h: Handle) -> i32;
    }
    extern "system" {
        fn GetLastError() -> u32;
    }

    const NO_PROXY: u32 = 1;
    const AUTOMATIC_PROXY: u32 = 4;
    const SECURE: u32 = 0x0080_0000;
    const STATUS_AS_NUMBER: u32 = 19 | 0x2000_0000;
    const RAW_HEADERS: u32 = 22;
    /// How long to wait for the response headers (90 s by default, whatever the other time limits say).
    const OPTION_RESPONSE_TIMEOUT: u32 = 7;
    /// Windows may send the user's sign-in to a server by itself; level 2 = never.
    const OPTION_AUTOLOGON: u32 = 77;
    const AUTOLOGON_NEVER: u32 = 2;

    struct Owned(Handle);
    impl Drop for Owned {
        fn drop(&mut self) {
            // SAFETY: a handle WinHTTP gave, closed once
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    const TOO_SLOW: &str = "انتهت المهلة قبل وصول الرد";
    const CUT: &str = "انقطع الاتصال بالموقع قبل أن يصل الرد كاملًا. تأكد من اتصالك بالإنترنت، ثم أعد المحاولة.";

    fn failure() -> String {
        // SAFETY: no arguments
        let code = unsafe { GetLastError() };
        match code {
            12002 => TOO_SLOW.to_string(),
            12007 => "لم يُعثر على الموقع (تحقّق من العنوان والاتصال بالإنترنت)".to_string(),
            12029 => "تعذّر الاتصال بالخادم (متوقّف، أو المنفذ خاطئ، أو لا اتصال بالإنترنت)".to_string(),
            12030 => CUT.to_string(),
            12152 => "الرد الذي أرسله الخادم غير مفهوم. تأكد أن العنوان لموقع ويب صحيح، ثم أعد المحاولة.".to_string(),
            12156 => "تعذّر الوصول إلى الموقع لأنه يحوّلك من عنوان إلى آخر مرات كثيرة. جرّب العنوان الأخير الصحيح للموقع.".to_string(),
            12175 => "لم يثق البرنامج بأمان الموقع، فتوقف الطلب. تأكد من كتابة عنوان الموقع بشكل صحيح، وجرّب موقعًا آخر.".to_string(),
            other => format!("تعذّر تنفيذ الطلب على الإنترنت، ورمز الخطأ من ويندوز: {other}. تأكد من اتصالك بالإنترنت ومن صحة العنوان، ثم أعد المحاولة."),
        }
    }

    fn owned(h: Handle) -> Result<Owned, String> {
        if h.is_null() {
            Err(failure())
        } else {
            Ok(Owned(h))
        }
    }

    fn check(ok: i32) -> Result<(), String> {
        if ok == 0 {
            Err(failure())
        } else {
            Ok(())
        }
    }

    /// (secure, host, port, path with query)
    fn split_url(url: &str) -> Result<(bool, String, u16, String), String> {
        let bad = || format!("العنوان «{url}» غير صالح. يجب أن يبدأ بـhttp:// أو https://");
        let (scheme, rest) = url.split_once("://").ok_or_else(bad)?;
        let secure = match scheme.to_ascii_lowercase().as_str() {
            "http" => false,
            "https" => true,
            _ => return Err(bad()),
        };
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, tail) = rest.split_at(end);
        if authority.contains('@') {
            return Err("ضع اسم المستخدم وكلمة السر في الترويسات بدلًا من العنوان".to_string());
        }
        let (host, port) = match authority.rsplit_once(':') {
            Some((h, p)) if !p.contains(']') => (h, Some(p.parse::<u16>().map_err(|_| bad())?)),
            _ => (authority, None),
        };
        if host.is_empty() || host.chars().any(|c| c.is_whitespace() || c.is_control() || c == '\\') {
            return Err(bad());
        }
        // the part after `#` stays with the caller; other bytes outside printable ASCII go percent-encoded
        let mut path = String::new();
        if !tail.starts_with('/') {
            path.push('/');
        }
        for b in tail.split('#').next().unwrap_or("").bytes() {
            if b > b' ' && b < 0x7f {
                path.push(b as char);
            } else {
                path.push_str(&format!("%{b:02X}"));
            }
        }
        Ok((secure, host.to_string(), port.unwrap_or(if secure { 443 } else { 80 }), path))
    }

    fn set_option(h: &Owned, option: u32, value: u32) -> Result<(), String> {
        // SAFETY: a live handle and a 4-byte value of this frame
        check(unsafe { WinHttpSetOption(h.0, option, (&value as *const u32).cast(), 4) })
    }

    fn send(req: &Request) -> Result<Response, String> {
        let (secure, host, port, path) = split_url(&req.url)?;
        let limit = Duration::from_secs_f64(req.seconds);
        let start = Instant::now();
        let ms = limit.as_millis().clamp(1, i32::MAX as u128) as i32;
        // this computer is never reached through a proxy
        let local = matches!(host.to_ascii_lowercase().as_str(), "localhost" | "127.0.0.1" | "[::1]");
        let (agent, host_w, verb, path_w) = (wide("Nahj"), wide(&host), wide(&req.method), wide(&path));
        let headers: String = req.headers.iter().map(|(k, v)| format!("{k}: {v}\r\n")).collect();
        let headers_w: Vec<u16> = headers.encode_utf16().collect();
        let body_len = u32::try_from(req.body.len()).map_err(|_| "جسم الطلب الذي ترسله أكبر من المسموح. أرسل جسمًا أصغر.".to_string())?;
        // SAFETY: every pointer is to a live, NUL-terminated (or length-given) buffer of this frame; handles are checked
        // before use and closed by `Owned` (the request first: reverse order of declaration)
        unsafe {
            let session = owned(WinHttpOpen(agent.as_ptr(), if local { NO_PROXY } else { AUTOMATIC_PROXY }, null(), null(), 0))?;
            check(WinHttpSetTimeouts(session.0, ms, ms, ms, ms))?;
            let connect = owned(WinHttpConnect(session.0, host_w.as_ptr(), port, 0))?;
            let request = owned(WinHttpOpenRequest(connect.0, verb.as_ptr(), path_w.as_ptr(), null(), null(), null(), if secure { SECURE } else { 0 }))?;
            set_option(&request, OPTION_RESPONSE_TIMEOUT, ms as u32)?;
            set_option(&request, OPTION_AUTOLOGON, AUTOLOGON_NEVER)?;
            let headers_ptr = if headers_w.is_empty() { null() } else { headers_w.as_ptr() };
            let body_ptr = if req.body.is_empty() { null() } else { req.body.as_ptr().cast() };
            check(WinHttpSendRequest(request.0, headers_ptr, headers_w.len() as u32, body_ptr, body_len, body_len, 0))?;
            // a silent server that hangs up after the limit is reported as slow, not as garbled: on a busy
            // machine the system's own timer can fire later than that
            check(WinHttpReceiveResponse(request.0, null_mut())).map_err(|e| if start.elapsed() >= limit { TOO_SLOW.to_string() } else { e })?;
            let mut status: u32 = 0;
            let mut len = 4u32;
            check(WinHttpQueryHeaders(request.0, STATUS_AS_NUMBER, null(), (&mut status as *mut u32).cast(), &mut len, null_mut()))?;
            // the first call says how long the headers are
            let mut bytes = 0u32;
            WinHttpQueryHeaders(request.0, RAW_HEADERS, null(), null_mut(), &mut bytes, null_mut());
            let mut raw = vec![0u16; bytes as usize / 2 + 1];
            check(WinHttpQueryHeaders(request.0, RAW_HEADERS, null(), raw.as_mut_ptr().cast(), &mut bytes, null_mut()))?;
            let raw = String::from_utf16_lossy(&raw[..bytes as usize / 2]);
            let mut response_headers: Vec<(String, String)> = Vec::new();
            for line in raw.split(['\r', '\n', '\0']).skip(1) {
                let Some((k, v)) = line.split_once(':') else { continue };
                let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
                match response_headers.iter_mut().find(|(n, _)| *n == k) {
                    Some((_, old)) => {
                        old.push_str(", ");
                        old.push_str(v);
                    }
                    None => response_headers.push((k, v.to_string())),
                }
            }
            let mut body = Vec::new();
            let mut chunk = [0u8; 16 * 1024];
            loop {
                // ask for what has arrived: a full-buffer read would wait on a server that drips bytes
                let mut available = 0u32;
                check(WinHttpQueryDataAvailable(request.0, &mut available))?;
                if available == 0 {
                    break;
                }
                let mut got = 0u32;
                check(WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), available.min(chunk.len() as u32), &mut got))?;
                if got == 0 {
                    break;
                }
                body.extend_from_slice(&chunk[..got as usize]);
                if body.len() > LIMIT {
                    return Err("الرد أكبر من 32 ميغابايت".to_string());
                }
                if start.elapsed() > limit {
                    return Err(TOO_SLOW.to_string());
                }
            }
            // a connection closed early must not look like a whole answer
            let declared = response_headers.iter().find(|(k, _)| k == "content-length").and_then(|(_, v)| v.parse::<usize>().ok());
            if req.method != "HEAD" && status != 304 && declared.is_some_and(|n| body.len() < n) {
                return Err(CUT.to_string());
            }
            Ok(Response { status, headers: response_headers, body })
        }
    }

    #[cfg(test)]
    mod tests {
        use super::split_url;

        #[test]
        fn urls() {
            assert_eq!(split_url("http://127.0.0.1:81/a b?x=1#z").unwrap(), (false, "127.0.0.1".into(), 81, "/a%20b?x=1".into()));
            assert_eq!(split_url("HTTPS://example.test").unwrap(), (true, "example.test".into(), 443, "/".into()));
            assert_eq!(split_url("http://[::1]?q").unwrap(), (false, "[::1]".into(), 80, "/?q".into()));
            assert_eq!(split_url("http://[::1]:8080#z").unwrap(), (false, "[::1]".into(), 8080, "/".into()));
            for bad in ["example.test", "ftp://x", "http://", "http://a b/", "http://u:p@x/", "http://x:99999/"] {
                assert!(split_url(bad).is_err(), "{bad}");
            }
        }
    }
}
