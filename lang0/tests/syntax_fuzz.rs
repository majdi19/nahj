//! Round 2, item 4: seeded random programs that mix the new forms (`=` in conditions, `≥ ≠`, comparison words, `+=`, `!`, prose words,
//! the conditional expression, the pipe). Each one is checked on: interpreter = VM (output and error codes), the wasm build (through
//! `fuzz_wasm.mjs`, which also runs the formatter's two styles), the Python output, and both formatter styles (same tree, same
//! output, short -> prose -> short stable, idempotent).
//!
//! `NAHJ_FUZZ_SEED` (default 20261201) and `NAHJ_FUZZ_N` (default 5000) change the run; the seed is printed.

#![cfg(feature = "fmt")]

use std::io::Write;
use std::process::{Command, Stdio};

use lang0::fmt::{format_with, Style};
use lang0::span::{ignoring_spans, FileId, SourceMap};
use lang0::Io;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn chance(&mut self, pct: usize) -> bool {
        self.below(100) < pct
    }
    fn pick<'a>(&mut self, v: &[&'a str]) -> &'a str {
        v[self.below(v.len())]
    }
}

const VARS: [&str; 3] = ["س", "ص", "ع"];

fn expr(r: &mut Rng, d: usize) -> String {
    let k = if d == 0 { r.below(2) } else { r.below(9) };
    match k {
        0 => r.below(10).to_string(),
        1 => r.pick(&VARS).to_string(),
        2 | 3 => format!("({} {} {})", expr(r, d - 1), r.pick(&["+", "-", "*"]), expr(r, d - 1)),
        4 => format!("(({}) % 7)", expr(r, d - 1)),
        5 if r.chance(50) => format!("((({}) % 6)!)", expr(r, d - 1)),
        5 => format!("(مضروب (({}) % 6))", expr(r, d - 1)),
        6 => format!("({} إذا {} وإلا {})", expr(r, d - 1), cond(r, d - 1), expr(r, d - 1)),
        7 => {
            let steps: Vec<&str> = (0..1 + r.below(2)).map(|_| r.pick(&["ضعف", "زيادة"])).collect();
            format!("({} ثم {})", expr(r, d - 1), steps.join(" ثم "))
        }
        _ => format!("(0 - {})", expr(r, d - 1)),
    }
}

fn cmp(r: &mut Rng) -> &'static str {
    r.pick(&[">", "<", ">=", "<=", "==", "!=", "≥", "≤", "≠", "=", "أكبر من", "أصغر من", "لا يقل عن", "لا يزيد عن", "يساوي", "لا يساوي"])
}

fn cond(r: &mut Rng, d: usize) -> String {
    let one = |r: &mut Rng| format!("{} {} {}", expr(r, d.min(1)), cmp(r), expr(r, d.min(1)));
    if r.chance(25) {
        format!("{} {} {}", one(r), r.pick(&["و", "أو"]), one(r))
    } else {
        one(r)
    }
}

fn block(r: &mut Rng, d: usize, ind: usize, out: &mut Vec<String>, counter: &mut usize) {
    for _ in 0..1 + r.below(3) {
        stmt(r, d, ind, out, counter);
    }
}

fn stmt(r: &mut Rng, d: usize, ind: usize, out: &mut Vec<String>, counter: &mut usize) {
    let pad = "    ".repeat(ind);
    let k = if d == 0 { r.below(5) } else { r.below(9) };
    match k {
        0 => out.push(format!("{pad}{} = ({}) % 997", r.pick(&VARS), expr(r, 2))),
        1 if r.chance(30) => out.push(format!("{pad}{} {} {}", r.pick(&["زد", "انقص"]), r.pick(&VARS), r.below(5))),
        1 if r.chance(30) => out.push(format!("{pad}{} += {}", r.pick(&VARS), r.pick(&VARS))),
        1 => out.push(format!("{pad}{} {} ({}) % 997", r.pick(&VARS), r.pick(&["+=", "-=", "*="]), expr(r, 2))),
        2 => out.push(format!("{pad}{} {}", r.pick(&["اطبع", "اكتب"]), expr(r, 2))),
        3 => out.push(format!("{pad}{} {} إذا {} وإلا {}", r.pick(&["اطبع", "اكتب"]), expr(r, 1), cond(r, 1), expr(r, 1))),
        // a definition at any depth: inside a block it shadows the outer name, and everything after it in that block reads the new one
        4 => out.push(format!("{pad}{} {} = ({}) % 997", r.pick(&["ليكن", "اجعل"]), r.pick(&VARS), expr(r, 2))),
        5 | 6 => {
            out.push(format!("{pad}{} {}", r.pick(&["إذا", "متى كان"]), cond(r, 1)));
            block(r, d - 1, ind + 1, out, counter);
            if r.chance(40) {
                out.push(format!("{pad}وإلا {} {}", r.pick(&["إذا", "متى كان"]), cond(r, 1)));
                block(r, d - 1, ind + 1, out, counter);
            }
            if r.chance(40) {
                out.push(format!("{pad}وإلا"));
                block(r, d - 1, ind + 1, out, counter);
            }
        }
        7 => {
            *counter += 1;
            let c = format!("ك{counter}");
            out.push(format!("{pad}ليكن {c} = 0"));
            out.push(format!("{pad}طالما {c} {} 3", r.pick(&["<", "أصغر من", "!=", "≠"])));
            out.push(format!("{pad}    {c} += 1"));
            block(r, d - 1, ind + 1, out, counter);
        }
        _ => {
            out.push(format!("{pad}كرر {} مرات", 1 + r.below(3)));
            block(r, d - 1, ind + 1, out, counter);
        }
    }
}

fn program(r: &mut Rng) -> String {
    let mut v = vec![
        "عرّف ضعف س".to_string(),
        "    أرجع س * 2".to_string(),
        "عرّف زيادة س".to_string(),
        "    أرجع س + 1".to_string(),
    ];
    for x in VARS {
        v.push(format!("{} {x} = {}", r.pick(&["ليكن", "اجعل"]), 1 + r.below(8)));
    }
    let mut counter = 0;
    for _ in 0..3 + r.below(5) {
        stmt(r, 2, 0, &mut v, &mut counter);
    }
    for x in VARS {
        v.push(format!("اطبع {x}"));
    }
    v.join("\n") + "\n"
}

fn run(src: &str, vm: bool) -> (String, Vec<&'static str>) {
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let (r, _) = lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, vm);
    (String::from_utf8_lossy(&out).replace("\r\n", "\n"), match r { Ok(()) => vec![], Err(d) => d.iter().map(|x| x.code).collect() })
}

fn ast_equal(a: &str, b: &str) -> bool {
    match (lang0::parser::parse(a, FileId(0)), lang0::parser::parse(b, FileId(0))) {
        (Ok(x), Ok(y)) => ignoring_spans(|| x == y),
        _ => false,
    }
}

fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Parse the JSON array of strings a helper prints (no escapes beyond those `json_str` writes plus `\uXXXX`).
fn parse_json_strings(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if c != '"' {
            continue;
        }
        let mut s = String::new();
        while let Some(c) = it.next() {
            match c {
                '"' => break,
                '\\' => match it.next() {
                    Some('n') => s.push('\n'),
                    Some('r') => s.push('\r'),
                    Some('t') => s.push('\t'),
                    Some('u') => {
                        let h: String = (0..4).filter_map(|_| it.next()).collect();
                        s.push(char::from_u32(u32::from_str_radix(&h, 16).unwrap_or(63)).unwrap_or('?'));
                    }
                    Some(o) => s.push(o),
                    None => {}
                },
                c => s.push(c),
            }
        }
        out.push(s);
    }
    out
}

fn helper(cmd: &mut Command, input: &str) -> Option<String> {
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    child.stdin.take()?.write_all(input.as_bytes()).ok()?;
    let o = child.wait_with_output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

#[test]
fn random_programs_agree_everywhere() {
    let seed: u64 = std::env::var("NAHJ_FUZZ_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(20261201);
    let n: usize = std::env::var("NAHJ_FUZZ_N").ok().and_then(|s| s.parse().ok()).unwrap_or(5000);
    eprintln!("syntax_fuzz: seed {seed}, {n} programs");
    let mut r = Rng(seed ^ 0x9E37_79B9_7F4A_7C15);
    let mut failures: Vec<String> = vec![];
    let mut fail = |i: usize, what: &str, src: &str| {
        if failures.len() < 12 {
            failures.push(format!("#{i} {what}\n{src}"));
        }
    };
    let mut programs = vec![];
    let (mut shorts, mut proses) = (vec![], vec![]);
    let mut python_codes: Vec<(usize, String)> = vec![];
    let (mut py_refused, mut outputs) = (std::collections::BTreeMap::<String, usize>::new(), vec![]);
    for i in 0..n {
        let src = program(&mut r);
        if let Err(d) = lang0::parser::parse(&src, FileId(0)) {
            fail(i, &format!("generator: does not parse {:?}", d.iter().map(|x| (x.code, x.message.clone())).collect::<Vec<_>>()), &src);
            programs.push(src);
            shorts.push(String::new());
            proses.push(String::new());
            outputs.push(String::new());
            continue;
        }
        let (io, ic) = run(&src, false);
        let (vo, vc) = run(&src, true);
        if (io.clone(), ic.clone()) != (vo, vc) {
            fail(i, "interpreter and VM differ", &src);
        }
        if !ic.is_empty() {
            fail(i, &format!("the program fails: {ic:?}"), &src);
        }
        let (s, p) = match (format_with(&src, Style::Short), format_with(&src, Style::Prose)) {
            (Ok(s), Ok(p)) => (s, p),
            (a, b) => {
                fail(i, &format!("formatter refused: short {:?} prose {:?}", a.err().map(|d| d[0].code), b.err().map(|d| d[0].code)), &src);
                (src.clone(), src.clone())
            }
        };
        if !ast_equal(&src, &s) || !ast_equal(&src, &p) {
            fail(i, "a style changed the tree", &src);
        }
        if run(&s, false) != (io.clone(), ic.clone()) || run(&p, false) != (io.clone(), ic.clone()) || run(&p, true) != (io.clone(), ic.clone()) {
            fail(i, "a style changed the output", &src);
        }
        if format_with(&p, Style::Short).as_deref().ok() != Some(s.as_str()) {
            fail(i, "prose -> short is not the short form", &src);
        }
        if format_with(&s, Style::Short).as_deref().ok() != Some(s.as_str()) || format_with(&p, Style::Prose).as_deref().ok() != Some(p.as_str()) {
            fail(i, "a style is not idempotent", &src);
        }
        #[cfg(feature = "codegen-python")]
        match lang0::codegen::python::transpile_source(&src, FileId(0), lang0::codegen::python::Options::default()) {
            Ok(code) => python_codes.push((i, code)),
            Err(d) => *py_refused.entry(d[0].code.to_string()).or_default() += 1,
        }
        programs.push(src);
        shorts.push(s);
        proses.push(p);
        outputs.push(io);
    }

    // Python: one process runs every transpiled program and prints each output
    #[cfg(feature = "codegen-python")]
    if !python_codes.is_empty() {
        let driver = "import sys, json, io, contextlib\ncodes = json.load(sys.stdin)\nres = []\nfor c in codes:\n    buf = io.StringIO()\n    try:\n        with contextlib.redirect_stdout(buf):\n            exec(compile(c, '<nahj>', 'exec'), {'__name__': '__main__'})\n        res.append(buf.getvalue())\n    except BaseException as e:\n        res.append('PYERR ' + repr(e))\nsys.stdout.buffer.write(json.dumps(res).encode('ascii'))\n";
        let input = format!("[{}]", python_codes.iter().map(|(_, c)| json_str(c)).collect::<Vec<_>>().join(","));
        let py = ["python", "python3", "py"].into_iter().find(|c| Command::new(c).arg("--version").output().map_or(false, |o| o.status.success()));
        if let Some(py) = py {
            let got = helper(Command::new(py).args(["-I", "-X", "utf8", "-c", driver]), &input).expect("python ran");
            let got = parse_json_strings(&got);
            assert_eq!(got.len(), python_codes.len(), "python results");
            for ((i, _), o) in python_codes.iter().zip(&got) {
                if o.replace("\r\n", "\n") != outputs[*i] {
                    fail(*i, &format!("python output differs: {}", &o.chars().take(80).collect::<String>()), &programs[*i]);
                }
            }
        }
    }

    // wasm: one node process runs every program and both styles
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let script = root.join("tests").join("fuzz_wasm.mjs");
    let input = format!("[{}]", programs.iter().map(|p| json_str(p)).collect::<Vec<_>>().join(","));
    let mut wasm_note = "node not found".to_string();
    if let Some(got) = helper(Command::new("node").arg(&script), &input) {
        let got = parse_json_strings(&got);
        assert_eq!(got.len(), programs.len() * 3, "wasm results");
        for i in 0..programs.len() {
            if programs[i].is_empty() || shorts[i].is_empty() {
                continue;
            }
            if got[i * 3].replace("\r\n", "\n") != outputs[i] {
                fail(i, &format!("wasm output differs: {}", got[i * 3].chars().take(80).collect::<String>()), &programs[i]);
            }
            if got[i * 3 + 1] != shorts[i] || got[i * 3 + 2] != proses[i] {
                fail(i, "wasm formatter differs from the native one", &programs[i]);
            }
        }
        wasm_note = "ran".into();
    }
    eprintln!("syntax_fuzz: {n} programs; python refused {py_refused:?}; python ran {}; wasm {wasm_note}; failures {}", python_codes.len(), failures.len());
    assert!(failures.is_empty(), "seed {seed}: {} failure(s) shown\n{}", failures.len(), failures.join("\n----\n"));
    assert!(wasm_note == "ran", "the wasm leg did not run");
}
