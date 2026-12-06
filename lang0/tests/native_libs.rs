//! Native (pure Rust) versions of the Arabic library names.
//!
//! - default build: every case of `native_cases.inc` (expected values taken from real Python 3.14)
//!   must come out of the native code with the same display, with no Python anywhere.
//! - `--features python`: the differential test runs the same calls through the Python bridge and
//!   compares native vs Python (skipped when Python is missing); plus date/time checks against Python.

use lang0::span::SourceMap;
use lang0::Io;

/// (python module, attribute, Nahj source of the arguments, expected display; "!" = must fail)
const CASES: &[(&str, &str, &[&str], &str)] = include!("native_cases.inc");

/// Depend on the machine (folder, time zone, OS): only compared with Python, not with fixed values.
const MACHINE_DEPENDENT: &[&str] = &["abspath", "getsize", "localtime", "timezone", "daylight", "sep", "name"];

fn run(src: &str) -> Result<String, String> {
    let mut sm = SourceMap::new();
    let id = sm.add("t.l0", src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let r = lang0::run_source(&mut sm, id, &mut Io { input: &mut inp, out: &mut out });
    let out = String::from_utf8_lossy(&out).replace("\r\n", "\n");
    match r {
        Ok(()) => Ok(out.strip_suffix('\n').unwrap_or(&out).to_string()),
        Err(d) => Err(format!("{}: {}", d[0].code, d[0].message)),
    }
}

/// The Arabic names of (python module, attribute) from the pylib files.
fn arabic(module: &str, attr: &str) -> (String, String, bool) {
    let (file, attr) = match module {
        "os.path" => ("os", format!("path.{attr}")),
        m => (m, attr.to_string()),
    };
    let reg = lang0::pylib::registry();
    let m = reg.modules.iter().find(|m| m.py_path == file).unwrap_or_else(|| panic!("no pylib file for {file}"));
    let e = m.members.iter().find(|e| e.py == attr).unwrap_or_else(|| panic!("{file}.{attr} is not in pylib"));
    (m.main_name().to_string(), e.ar.clone(), e.kind == lang0::pylib::Kind::Const)
}

/// Nahj program that calls the native name through the explicit form `NAME ARG مع ARG من MODULE`.
fn native_program(module: &str, attr: &str, args: &[&str]) -> String {
    let (m, name, is_const) = arabic(module, attr);
    if is_const {
        return format!("استخدم {m}\nاطبع {name}\n");
    }
    let call = match args.split_first() {
        None => format!("{name} من {m}"),
        Some((first, rest)) => {
            let more: String = rest.iter().map(|a| format!(" مع {a}")).collect();
            format!("{name} {first}{more} من {m}")
        }
    };
    format!("استخدم {m}\nاطبع ({call})\n")
}

fn tokens(s: &str) -> Vec<&str> {
    s.split(|c: char| "[]{}،,: ".contains(c)).filter(|t| !t.is_empty()).collect()
}

/// Same text, or the same numbers: ints exactly, floats within 1e-12 relative (last-digit libm differences).
fn same(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let (ta, tb) = (tokens(a), tokens(b));
    if ta.len() != tb.len() {
        return false;
    }
    ta.iter().zip(&tb).all(|(x, y)| {
        if x == y {
            return true;
        }
        match (x.parse::<f64>(), y.parse::<f64>()) {
            (Ok(p), Ok(q)) => {
                let int_like = |t: &str| t.bytes().all(|c| c.is_ascii_digit() || c == b'-');
                int_like(x) == int_like(y) && (p - q).abs() <= 1e-12 * p.abs().max(q.abs()).max(1.0)
            }
            _ => false,
        }
    })
}

#[test]
fn native_values_match_python_values() {
    let mut bad = vec![];
    for (module, attr, args, expected) in CASES {
        if MACHINE_DEPENDENT.contains(attr) {
            continue;
        }
        let src = native_program(module, attr, args);
        let got = run(&src);
        let ok = match (&got, *expected) {
            (Err(_), "!") => true,
            (Ok(g), e) => e != "!" && same(g, e),
            _ => false,
        };
        if !ok {
            bad.push(format!("{module}.{attr} {args:?}: expected {expected:?}, got {got:?}\n{src}"));
        }
    }
    assert!(bad.is_empty(), "{} of {} native cases differ:\n{}", bad.len(), CASES.len(), bad.join("\n"));
}

#[test]
fn native_needs_no_python_even_in_the_python_build() {
    // the module is native: `استخدم` must not import (or require) Python
    assert_eq!(run("استخدم إحصاء\nاطبع متوسط (قائمة 1 و 2 و 3 و 4) من إحصاء").unwrap(), "2.5");
}

#[test]
fn the_playground_python_example_runs_natively() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/playground/10-بايثون.l0")).unwrap();
    let out = run(&src).unwrap();
    assert_eq!(out, "جذر 16: 4.0\nباي: 3.141592653589793\nمضروب 6: 720\n2 أس 10: 1024.0\nالمتوسط: 75.0\nالوسيط: 77.5\nالانحراف المعياري: 15.811388300841896");
}

#[test]
fn random_is_seedable_and_in_range() {
    let prog = "استخدم عشوائي\nبذرة 7 من عشوائي\nاطبع (صحيح 1 مع 6 من عشوائي)\nاطبع (عشري من عشوائي)\nاطبع (اختر (قائمة 1 و 2 و 3) من عشوائي)\n";
    let a = run(prog).unwrap();
    assert_eq!(a, run(prog).unwrap(), "same seed, same numbers");
    let l: Vec<&str> = a.lines().collect();
    let r: i64 = l[0].parse().unwrap();
    assert!((1..=6).contains(&r));
    let f: f64 = l[1].parse().unwrap();
    assert!((0.0..1.0).contains(&f));
    assert!(["1", "2", "3"].contains(&l[2]));
    let other = run(&prog.replace("بذرة 7", "بذرة 8")).unwrap();
    assert_ne!(a, other);
}

#[test]
fn random_functions_behave() {
    let prog = "استخدم عشوائي
بذرة 1 من عشوائي
ليكن خ = خلط (قائمة 1 و 2 و 3 و 4 و 5) من عشوائي
اطبع (مجموع خ) و (طول خ)
اطبع طول (عينة (قائمة 1 و 2 و 3 و 4 و 5) مع 3 من عشوائي)
اطبع طول (اختيارات (قائمة 1 و 2) مع (قائمة 1 و 1) مع 5 من عشوائي)
اطبع مدى 10 مع 11 من عشوائي
";
    assert_eq!(run(prog).unwrap(), "15 5\n3\n5\n10");
}

#[test]
fn json_keeps_arabic_and_supports_indent() {
    let out = run("استخدم جيسون\nاطبع (حول (قاموس \"اسم\" هو \"مجدي\" و \"علامات\" هو (قائمة 1 و 2)) من جيسون)").unwrap();
    assert_eq!(out, "{\"اسم\": \"مجدي\", \"علامات\": [1, 2]}");
    let ind = run("استخدم جيسون\nاطبع (حول (قاموس \"أ\" هو (قائمة 1 و 2)) مع 2 من جيسون)").unwrap();
    assert_eq!(ind, "{\n  \"أ\": [\n    1,\n    2\n  ]\n}");
    let back = run("استخدم جيسون\nليكن د = اقرأ \"{{\\\"اسم\\\": \\\"مجدي\\\"}}\" من جيسون\nاطبع (قيمة \"اسم\" من د)").unwrap();
    assert_eq!(back, "مجدي");
}

#[test]
fn time_and_date_work_without_python() {
    // gmtime / strftime / strptime are fixed-input and zone-free
    let t = run("استخدم وقت\nاطبع (تنسيق \"%Y-%m-%d %H:%M:%S %a %b\" مع (عالمي 1000000000) من وقت)").unwrap();
    assert_eq!(t, "2001-09-09 01:46:40 Sun Sep");
    let d = run("استخدم تاريخ\nليكن م = تحليل \"2026-11-28 21:05:09\" مع \"%Y-%m-%d %H:%M:%S\" من تاريخ\nاطبع (سنة م) و (ساعة م)\nليكن ر = رتبة 739000 من تاريخ\nاطبع (سنة ر) و (شهر ر) و (يوم ر)").unwrap();
    assert_eq!(d, "2026 21
2024 4 24");
    let n = run("استخدم تاريخ\nاطبع (سنة الآن) > 2025").unwrap();
    assert_eq!(n, "صح");
    let z = run("استخدم وقت\nليكن س = 1700000000\nاطبع (توقيت (محلي س من وقت) من وقت) == س").unwrap();
    assert_eq!(z, "صح");
}

#[test]
fn files_helpers() {
    let j = run("استخدم نظام\nاطبع (اتحد \"أ\" مع \"ب\" من نظام)").unwrap();
    assert!(j == "أ/ب" || j == "أ\\ب", "{j}");
    assert_eq!(run("استخدم نظام\nاطبع (وجد \"src\" من نظام) و (دليل \"src\" من نظام) و (ملف \"src\" من نظام)").unwrap(), "صح صح خطأ");
    assert!(run("استخدم نظام\nاطبع (محتويات \"src\" من نظام)").unwrap().contains("lib.rs"));
}

#[cfg(feature = "python")]
mod differential {
    use super::*;
    use pyo3::prelude::*;

    fn python_available() -> bool {
        std::panic::catch_unwind(|| Python::attach(|py| py.import("math").is_ok())).unwrap_or(false)
    }

    /// The same call through the Python bridge: `نادِ "attr" من م مع ...`.
    fn python_program(module: &str, attr: &str, args: &[&str], is_const: bool) -> String {
        let imp = format!("ليكن م = حاول بايثون \"{module}\"\n");
        if is_const {
            return format!("{imp}اطبع (خاصية \"{attr}\" من م)\n");
        }
        let more: String = args.iter().map(|a| format!(" مع {a}")).collect();
        format!("{imp}اطبع (نادِ \"{attr}\" من م{more})\n")
    }

    #[test]
    fn every_case_matches_python() {
        if !python_available() {
            eprintln!("تخطّي: بايثون غير موجود");
            return;
        }
        let mut bad = vec![];
        for (module, attr, args, _) in CASES {
            let (_, _, is_const) = arabic(module, attr);
            let (pm, pa) = (*module, *attr);
            let native = run(&native_program(module, attr, args));
            let py = run(&python_program(pm, pa, args, is_const));
            let ok = match (&native, &py) {
                (Ok(n), Ok(p)) => {
                    // the bridge wraps results: `نجاح X` / `فشل "..."`
                    match p.strip_prefix("نجاح ") {
                        Some(x) => {
                            let x = x.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(x);
                            same(n, x) || same(n, &p["نجاح ".len()..])
                        }
                        None => p.starts_with("فشل") && false,
                    }
                }
                (Err(_), Ok(p)) => p.starts_with("فشل"),
                _ => false,
            };
            if !ok {
                bad.push(format!("{module}.{attr} {args:?}\n  native: {native:?}\n  python: {py:?}"));
            }
        }
        assert!(bad.is_empty(), "{} of {} differ:\n{}", bad.len(), CASES.len(), bad.join("\n"));
    }

    fn py_eval(code: &str) -> String {
        Python::attach(|py| {
            let g = pyo3::types::PyDict::new(py);
            py.run(&std::ffi::CString::new("import time, datetime\n").unwrap(), Some(&g), None).unwrap();
            let r = py.eval(&std::ffi::CString::new(code).unwrap(), Some(&g), None).unwrap();
            r.str().unwrap().to_string()
        })
    }

    #[test]
    fn dates_and_times_match_python() {
        if !python_available() {
            return;
        }
        // strftime with a fixed broken-down time (a Python tuple, a Nahj list)
        let fmts = ["%Y-%m-%d %H:%M:%S", "%a %A %b %B %d %j %I %p %y %%", "%e|%w|%f"];
        for f in &fmts[..2] {
            let want = py_eval(&format!("time.strftime('{f}', (2026, 11, 28, 21, 5, 9, 5, 332, 0))"));
            let got = run(&format!("استخدم وقت\nاطبع (تنسيق \"{f}\" مع (قائمة 2026 و 11 و 28 و 21 و 5 و 9 و 5 و 332 و 0) من وقت)")).unwrap();
            assert_eq!(got, want, "{f}");
        }
        // mktime(localtime(t)) round trip and localtime fields agree with Python
        for t in [0i64, 1_700_000_000, 1_720_000_000, 1_690_000_000] {
            let want = py_eval(&format!("list(time.localtime({t}))[:6] + [time.localtime({t}).tm_wday, time.localtime({t}).tm_yday]"));
            let got = run(&format!("استخدم وقت\nاطبع (محلي {t} من وقت)")).unwrap();
            let got_head: Vec<&str> = got.trim_matches(|c| c == '[' || c == ']').split('،').map(str::trim).take(8).collect();
            let want_v: Vec<String> = want.trim_matches(|c| c == '[' || c == ']').split(',').map(|x| x.trim().to_string()).collect();
            assert_eq!(got_head, want_v.iter().map(String::as_str).collect::<Vec<_>>(), "localtime {t}");
            let want_mk = py_eval(&format!("time.mktime(time.localtime({t}))"));
            let got_mk = run(&format!("استخدم وقت\nاطبع (توقيت (محلي {t} من وقت) من وقت)")).unwrap();
            assert_eq!(got_mk, want_mk, "mktime {t}");
        }
        // datetime: strptime / fromtimestamp / fromordinal / combine
        let want = py_eval("[(lambda d: (d.year, d.month, d.day, d.hour, d.minute, d.second))(datetime.datetime.strptime('2026-11-28 21:05:09', '%Y-%m-%d %H:%M:%S'))]");
        assert_eq!(want, "[(2026, 11, 28, 21, 5, 9)]");
        let got = run("استخدم تاريخ\nليكن م = تحليل \"2026-11-28 21:05:09\" مع \"%Y-%m-%d %H:%M:%S\" من تاريخ\nاطبع (سنة م) و (شهر م) و (يوم م) و (ساعة م) و (دقيقة م) و (ثانية م)").unwrap();
        assert_eq!(got, "2026 11 28 21 5 9");
        for ord in [1i64, 738000, 739000, 3652059] {
            let d = py_eval(&format!("(lambda d: (d.year, d.month, d.day))(datetime.date.fromordinal({ord}))"));
            let got = run(&format!("استخدم تاريخ\nليكن م = رتبة {ord} من تاريخ\nاطبع (سنة م) و (شهر م) و (يوم م)")).unwrap();
            let want = d.trim_matches(|c| c == '(' || c == ')').replace(", ", " ");
            assert_eq!(got, want, "ordinal {ord}");
        }
        for ts in [0i64, 1_700_000_000] {
            let d = py_eval(&format!("(lambda d: (d.year, d.month, d.day, d.hour, d.minute, d.second))(datetime.datetime.fromtimestamp({ts}))"));
            let got = run(&format!("استخدم تاريخ\nليكن م = طابع {ts} من تاريخ\nاطبع (سنة م) و (شهر م) و (يوم م) و (ساعة م) و (دقيقة م) و (ثانية م)")).unwrap();
            assert_eq!(got, d.trim_matches(|c| c == '(' || c == ')').replace(", ", " "), "fromtimestamp {ts}");
        }
    }

    #[test]
    fn listdir_matches_python() {
        if !python_available() {
            return;
        }
        let want = py_eval("sorted(__import__('os').listdir('src'))");
        let got = run("استخدم نظام\nاطبع (مرتبة (محتويات \"src\" من نظام))").unwrap();
        let w: Vec<String> = want.trim_matches(|c| c == '[' || c == ']').split(", ").map(|x| x.trim_matches('\'').to_string()).collect();
        let g: Vec<String> = got.trim_matches(|c| c == '[' || c == ']').split('،').map(|x| x.trim().trim_matches('"').to_string()).collect();
        assert_eq!(g, w);
    }
}

/// Every native name must be one the pylib data files define (the Arabic names live only there).
#[test]
fn every_native_name_has_an_arabic_name_in_pylib() {
    let reg = lang0::pylib::registry();
    let mut total = 0;
    for py in ["math", "statistics", "random", "time", "datetime", "string", "json", "os", "pathlib"] {
        let m = reg.modules.iter().find(|m| m.py_path == py).unwrap_or_else(|| panic!("no pylib file for {py}"));
        for n in lang0::stdlib::nlib::names(py) {
            assert!(m.members.iter().any(|e| e.py == n), "{py}.{n} is native but has no Arabic name in pylib/{py}.txt");
            total += 1;
        }
    }
    assert!(total >= 130, "{total}");
}
