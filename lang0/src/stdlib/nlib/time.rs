//! Native `time` (وقت), std only. Times are lists like Python's `struct_time`:
//! `[سنة، شهر، يوم، ساعة، دقيقة، ثانية، يوم_الأسبوع (الاثنين=٠)، يوم_السنة، صيفي]`.
//! In the browser the wall clock is whatever the page passed to `set_clock` before the run
//! (frozen during the run); `انتظار`, `رتيب`, `دقة`, `معالج` answer «غير متاح بالمتصفح».
//! Not native: `get_clock_info`, `struct_time` (type), `tzname`.

use super::*;

pub static TABLE: &[(&str, Item)] = &[
    ("time", Item::F(time)),
    ("sleep", Item::F(sleep)),
    ("monotonic", Item::F(monotonic)),
    ("perf_counter", Item::F(monotonic)),
    ("process_time", Item::F(monotonic)),
    ("localtime", Item::F(localtime)),
    ("gmtime", Item::F(gmtime)),
    ("mktime", Item::F(mktime)),
    ("strftime", Item::F(strftime)),
    ("strptime", Item::F(strptime)),
    ("timezone", Item::K(|| Value::Int(-std_offset())) ),
    ("daylight", Item::K(|| Value::Int(has_dst() as i64))),
];

#[allow(dead_code)]
pub(crate) const NO_BROWSER: &str = "هذه الميزة غير متاحة عند تشغيل البرنامج في المتصفح";

// ---------------------------------------------------------------- clock and zone

pub(crate) fn now_unix() -> Result<f64, String> {
    #[cfg(target_arch = "wasm32")]
    {
        let (s, _) = crate::wasm::clock();
        if s == 0.0 {
            return Err(NO_BROWSER.into());
        }
        Ok(s)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .map_err(|_| "ساعة الجهاز قبل سنة ١٩٧٠".to_string())
    }
}

#[cfg(windows)]
fn local_offset(utc: i64) -> i64 {
    // The zone's CURRENT rules applied to every year, like the C runtime (and so Python) does.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct St {
        y: u16,
        mo: u16,
        dow: u16,
        d: u16,
        h: u16,
        mi: u16,
        s: u16,
        ms: u16,
    }
    #[repr(C)]
    struct Tzi {
        bias: i32,
        std_name: [u16; 32],
        std_date: St,
        std_bias: i32,
        dst_name: [u16; 32],
        dst_date: St,
        dst_bias: i32,
    }
    extern "system" {
        fn GetTimeZoneInformation(tz: *mut Tzi) -> u32;
    }
    // SAFETY: plain-data struct (all integers) filled in by the call.
    let mut z: Tzi = unsafe { std::mem::zeroed() };
    if unsafe { GetTimeZoneInformation(&mut z) } == 0xFFFF_FFFF {
        return 0;
    }
    let std_off = -((z.bias + z.std_bias) as i64) * 60;
    if z.std_date.mo == 0 || z.dst_date.mo == 0 {
        return std_off;
    }
    let dst_off = -((z.bias + z.dst_bias) as i64) * 60;
    // seconds since local midnight Jan 1 of `y` of a relative rule (nth weekday of a month)
    let rule = |y: i64, r: &St| -> i64 {
        let first = days_from_civil(y, r.mo as i64, 1);
        let wd_first = (first + 4).rem_euclid(7); // Sunday = 0
        let mut day = 1 + (r.dow as i64 - wd_first).rem_euclid(7) + 7 * (r.d as i64 - 1);
        while day > days_in_month(y, r.mo as i64) {
            day -= 7;
        }
        (first + day - 1) * 86400 + r.h as i64 * 3600 + r.mi as i64 * 60 + r.s as i64
    };
    let y = civil_from_days((utc + std_off).div_euclid(86400)).0;
    let (start, end) = (rule(y, &z.dst_date), rule(y, &z.std_date)); // start in standard time, end in daylight time
    let (ls, ld) = (utc + std_off, utc + dst_off);
    let dst = if start < end { ls >= start && ld < end } else { ls >= start || ld < end };
    if dst {
        dst_off
    } else {
        std_off
    }
}

#[cfg(all(unix, not(target_arch = "wasm32")))]
fn local_offset(utc: i64) -> i64 {
    use std::os::raw::{c_char, c_int, c_long};
    #[repr(C)]
    struct Tm {
        f: [c_int; 9],
        gmtoff: c_long,
        zone: *const c_char,
    }
    extern "C" {
        fn localtime_r(t: *const c_long, out: *mut Tm) -> *mut Tm;
    }
    let t = utc as c_long;
    let mut tm = Tm { f: [0; 9], gmtoff: 0, zone: std::ptr::null() };
    // SAFETY: `tm` has the layout of the platform `struct tm` (nine ints, gmtoff, zone) on 64-bit unix.
    if unsafe { localtime_r(&t, &mut tm) }.is_null() {
        return 0;
    }
    tm.gmtoff as i64
}

#[cfg(target_arch = "wasm32")]
fn local_offset(_utc: i64) -> i64 {
    crate::wasm::clock().1 as i64
}

#[cfg(not(any(windows, unix, target_arch = "wasm32")))]
fn local_offset(_utc: i64) -> i64 {
    0
}

fn year_offsets() -> (i64, i64) {
    let now = now_unix().unwrap_or(0.0) as i64;
    let y = civil_from_days(now.div_euclid(86400)).0;
    (local_offset(days_from_civil(y, 1, 1) * 86400), local_offset(days_from_civil(y, 7, 1) * 86400))
}

fn std_offset() -> i64 {
    let (a, b) = year_offsets();
    a.min(b)
}

fn has_dst() -> bool {
    let (a, b) = year_offsets();
    a != b
}

// ---------------------------------------------------------------- calendar maths (proleptic Gregorian)

pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub(crate) fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m, d)
}

pub(crate) fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub(crate) fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => 28 + is_leap(y) as i64,
    }
}

/// Monday = 0.
pub(crate) fn weekday(days: i64) -> i64 {
    (days + 3).rem_euclid(7)
}

pub(crate) fn yday(y: i64, m: i64, d: i64) -> i64 {
    days_from_civil(y, m, d) - days_from_civil(y, 1, 1) + 1
}

/// Broken-down fields of `secs` shifted by `off` seconds.
struct Tm {
    y: i64,
    mo: i64,
    d: i64,
    h: i64,
    mi: i64,
    s: i64,
    wd: i64,
    yd: i64,
}

fn break_down(secs: i64, off: i64) -> Tm {
    let t = secs + off;
    let days = t.div_euclid(86400);
    let r = t.rem_euclid(86400);
    let (y, mo, d) = civil_from_days(days);
    Tm { y, mo, d, h: r / 3600, mi: r % 3600 / 60, s: r % 60, wd: weekday(days), yd: yday(y, mo, d) }
}

fn tm_value(t: &Tm, dst: i64) -> Value {
    Value::list([t.y, t.mo, t.d, t.h, t.mi, t.s, t.wd, t.yd, dst].iter().map(|x| Value::Int(*x)).collect())
}

/// Seconds argument (`None` = now).
fn secs_arg(a: &[Value]) -> Result<i64, String> {
    match a.first() {
        None | Some(Value::Unit) => Ok(now_unix()?.floor() as i64),
        Some(v) => {
            let f = num(v)?;
            if !f.is_finite() || f.abs() > 1e14 {
                return Err("الوقت المعطى كبير جدًا، ولا يستطيع البرنامج التعامل معه. اكتب وقتًا أقرب إلى يومنا.".into());
            }
            Ok(f.floor() as i64)
        }
    }
}

fn tm_from_value(v: &Value) -> Result<Tm, String> {
    let l = list(v)?;
    if l.len() != 9 {
        return Err("يجب أن يكون وقت التفصيل قائمة من ٩ أعداد (مثل ناتج «محلي»)".into());
    }
    let n: Vec<i64> = l.iter().map(int).collect::<Result<_, _>>()?;
    if !(1..=9999).contains(&n[0]) {
        return Err("السنة خارج المدى المسموح. اجعل السنة بين 1 و9999.".into());
    }
    if !(1..=12).contains(&n[1]) || n[2] < 1 || n[2] > days_in_month(n[0], n[1]) || !(0..24).contains(&n[3]) || !(0..60).contains(&n[4]) || !(0..62).contains(&n[5]) {
        return Err("إحدى خانات الوقت خارج المدى المسموح، مثل الشهر أو اليوم أو الساعة. اجعل الشهر بين 1 و12 واليوم والساعة ضمن مداهما الصحيح.".into());
    }
    Ok(Tm { y: n[0], mo: n[1], d: n[2], h: n[3], mi: n[4], s: n[5], wd: weekday(days_from_civil(n[0], n[1], n[2])), yd: yday(n[0], n[1], n[2]) })
}

// ---------------------------------------------------------------- functions

fn time(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 0, 0)?;
    fl(now_unix()?)
}

fn sleep(it: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    let s = num(&a[0])?;
    if s < 0.0 || !s.is_finite() {
        return Err("يجب أن تكون مدة الانتظار صفرًا أو أكثر".into());
    }
    // like Python: the wait is kept in nanoseconds in an i64 (about 292 years); more is an overflow, not a sleep that never ends
    if s > 9.2e9 {
        return Err(overflow());
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = it;
        Err(NO_BROWSER.into())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = it.io.out.flush();
        std::thread::sleep(std::time::Duration::from_secs_f64(s));
        Ok(it.make_none())
    }
}

fn monotonic(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 0, 0)?;
    #[cfg(target_arch = "wasm32")]
    {
        Err(NO_BROWSER.into())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        static ORIGIN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        fl(ORIGIN.get_or_init(std::time::Instant::now).elapsed().as_secs_f64())
    }
}

fn localtime(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 0, 1)?;
    let s = secs_arg(a)?;
    let off = local_offset(s);
    let dst = (off != std_offset() && has_dst()) as i64;
    Ok(tm_value(&break_down(s, off), dst))
}

fn gmtime(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 0, 1)?;
    Ok(tm_value(&break_down(secs_arg(a)?, 0), 0))
}

fn mktime(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    let t = tm_from_value(&a[0])?;
    let guess = days_from_civil(t.y, t.mo, t.d) * 86400 + t.h * 3600 + t.mi * 60 + t.s;
    let off = local_offset(guess - local_offset(guess));
    fl((guess - off) as f64)
}

const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// `strftime`-style formatting of broken-down fields (C locale names).
pub(crate) fn format_tm(fmt: &str, y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64, us: i64) -> Result<String, String> {
    let wd = weekday(days_from_civil(y, mo, d));
    let mut out = String::new();
    let mut it = fmt.chars();
    while let Some(c) = it.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let Some(f) = it.next() else { return Err("انتهى القالب بعلامة % وحدها دون حرف بعدها. اكتب بعد % حرف الرمز المطلوب، أو اكتب %% إن أردت علامة % نفسها.".into()) };
        match f {
            'Y' => out.push_str(&format!("{y}")),
            'y' => out.push_str(&format!("{:02}", y.rem_euclid(100))),
            'm' => out.push_str(&format!("{mo:02}")),
            'd' => out.push_str(&format!("{d:02}")),
            'e' => out.push_str(&format!("{d:2}")),
            'H' => out.push_str(&format!("{h:02}")),
            'I' => out.push_str(&format!("{:02}", if h % 12 == 0 { 12 } else { h % 12 })),
            'M' => out.push_str(&format!("{mi:02}")),
            'S' => out.push_str(&format!("{s:02}")),
            'f' => out.push_str(&format!("{us:06}")),
            'p' => out.push_str(if h < 12 { "AM" } else { "PM" }),
            'j' => out.push_str(&format!("{:03}", yday(y, mo, d))),
            'a' => out.push_str(&DAYS[wd as usize][..3]),
            'A' => out.push_str(DAYS[wd as usize]),
            'b' => out.push_str(&MONTHS[mo as usize - 1][..3]),
            'B' => out.push_str(MONTHS[mo as usize - 1]),
            'w' => out.push_str(&format!("{}", (wd + 1) % 7)),
            'F' => out.push_str(&format!("{y:04}-{mo:02}-{d:02}")),
            'T' => out.push_str(&format!("{h:02}:{mi:02}:{s:02}")),
            'D' => out.push_str(&format!("{mo:02}/{d:02}/{:02}", y.rem_euclid(100))),
            'c' => out.push_str(&format!("{} {} {d:2} {h:02}:{mi:02}:{s:02} {y}", &DAYS[wd as usize][..3], &MONTHS[mo as usize - 1][..3])),
            'x' => out.push_str(&format!("{mo:02}/{d:02}/{:02}", y.rem_euclid(100))),
            'X' => out.push_str(&format!("{h:02}:{mi:02}:{s:02}")),
            '%' => out.push('%'),
            o => return Err(format!("الرمز %{o} لا يُقبل في قالب التنسيق. استبدله برمز مدعوم في التنسيق، مثل %Y أو %m أو %d.")),
        }
    }
    Ok(out)
}

fn strftime(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 2)?;
    let t = match a.get(1) {
        Some(v) => tm_from_value(v)?,
        None => {
            let s = now_unix()?.floor() as i64;
            break_down(s, local_offset(s))
        }
    };
    Ok(Value::string(format_tm(text(&a[0])?, t.y, t.mo, t.d, t.h, t.mi, t.s, 0)?))
}

/// Parsed pieces of a date/time text.
#[derive(Default)]
pub(crate) struct Parsed {
    pub y: Option<i64>,
    pub mo: Option<i64>,
    pub d: Option<i64>,
    pub h: i64,
    pub mi: i64,
    pub s: i64,
    pub us: i64,
    pub pm: Option<bool>,
    pub yday: Option<i64>,
}

fn take_num(s: &mut &str, max: usize) -> Option<i64> {
    let n = s.bytes().take(max).take_while(|b| b.is_ascii_digit()).count();
    if n == 0 {
        return None;
    }
    let v = s[..n].parse().ok()?;
    *s = &s[n..];
    Some(v)
}

fn take_name(s: &mut &str, names: &[&str], short: bool) -> Option<i64> {
    for (i, n) in names.iter().enumerate() {
        let n = if short { &n[..3] } else { n };
        if s.get(..n.len()).map_or(false, |x| x.eq_ignore_ascii_case(n)) {
            *s = &s[n.len()..];
            return Some(i as i64);
        }
    }
    None
}

pub(crate) fn parse_tm(input: &str, fmt: &str) -> Result<Parsed, String> {
    let bad = || format!("النص «{input}» لا يطابق القالب «{fmt}»");
    let mut p = Parsed::default();
    let mut s = input;
    let mut f = fmt.chars();
    while let Some(c) = f.next() {
        if c.is_whitespace() {
            s = s.trim_start();
            continue;
        }
        if c != '%' {
            s = s.strip_prefix(c).ok_or_else(bad)?;
            continue;
        }
        let d = f.next().ok_or_else(|| "انتهى القالب بعلامة % وحدها دون حرف بعدها. اكتب بعد % حرف الرمز المطلوب، أو اكتب %% إن أردت علامة % نفسها.".to_string())?;
        match d {
            'Y' => p.y = Some(take_num(&mut s, 4).ok_or_else(bad)?),
            'y' => {
                let v = take_num(&mut s, 2).ok_or_else(bad)?;
                p.y = Some(if v < 69 { 2000 + v } else { 1900 + v });
            }
            'm' => p.mo = Some(take_num(&mut s, 2).ok_or_else(bad)?),
            'd' | 'e' => {
                s = s.trim_start_matches(' ');
                p.d = Some(take_num(&mut s, 2).ok_or_else(bad)?)
            }
            'H' => p.h = take_num(&mut s, 2).ok_or_else(bad)?,
            'I' => p.h = take_num(&mut s, 2).ok_or_else(bad)?,
            'M' => p.mi = take_num(&mut s, 2).ok_or_else(bad)?,
            'S' => p.s = take_num(&mut s, 2).ok_or_else(bad)?,
            'f' => {
                let n = s.bytes().take(6).take_while(|b| b.is_ascii_digit()).count();
                if n == 0 {
                    return Err(bad());
                }
                p.us = format!("{:0<6}", &s[..n]).parse().map_err(|_| bad())?;
                s = &s[n..];
            }
            'j' => p.yday = Some(take_num(&mut s, 3).ok_or_else(bad)?),
            'b' | 'B' => {
                let m = take_name(&mut s, &MONTHS, false).or_else(|| take_name(&mut s, &MONTHS, true)).ok_or_else(bad)?;
                p.mo = Some(m + 1);
            }
            'a' | 'A' => {
                take_name(&mut s, &DAYS, false).or_else(|| take_name(&mut s, &DAYS, true)).ok_or_else(bad)?;
            }
            'p' => {
                let u = s.get(..2).map(|x| x.to_ascii_uppercase());
                match u.as_deref() {
                    Some("AM") => p.pm = Some(false),
                    Some("PM") => p.pm = Some(true),
                    _ => return Err(bad()),
                }
                s = &s[2..];
            }
            '%' => s = s.strip_prefix('%').ok_or_else(bad)?,
            o => return Err(format!("الرمز %{o} لا يُقبل في قالب قراءة الوقت. استبدله برمز مدعوم في القراءة، مثل %Y أو %m أو %d.")),
        }
    }
    if !s.is_empty() {
        return Err(format!("يوجد نص زائد بعد القالب: «{s}»"));
    }
    if let Some(pm) = p.pm {
        if !(1..=12).contains(&p.h) {
            return Err(bad());
        }
        p.h = p.h % 12 + if pm { 12 } else { 0 };
    }
    if let (Some(yd), Some(y)) = (p.yday, p.y) {
        if p.mo.is_none() && p.d.is_none() {
            let (_, m, d) = civil_from_days(days_from_civil(y, 1, 1) + yd - 1);
            p.mo = Some(m);
            p.d = Some(d);
        }
    }
    let (y, m, d) = (p.y.unwrap_or(1900), p.mo.unwrap_or(1), p.d.unwrap_or(1));
    if !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) {
        return Err(format!("تاريخ غير صحيح بالنص «{input}»"));
    }
    if p.h > 23 || p.mi > 59 || p.s > 61 {
        return Err(format!("وقت غير صحيح بالنص «{input}»"));
    }
    Ok(p)
}

fn strptime(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 2)?;
    let fmt = if a.len() == 2 { text(&a[1])? } else { "%a %b %d %H:%M:%S %Y" };
    let p = parse_tm(text(&a[0])?, fmt)?;
    let (y, m, d) = (p.y.unwrap_or(1900), p.mo.unwrap_or(1), p.d.unwrap_or(1));
    let t = Tm { y, mo: m, d, h: p.h, mi: p.mi, s: p.s, wd: weekday(days_from_civil(y, m, d)), yd: yday(y, m, d) };
    Ok(tm_value(&t, -1))
}

// shared with `date.rs`
pub(crate) fn civil_of_secs(secs: i64, off: i64) -> (i64, i64, i64, i64, i64, i64) {
    let t = break_down(secs, off);
    (t.y, t.mo, t.d, t.h, t.mi, t.s)
}

pub(crate) fn local_offset_at(utc: i64) -> i64 {
    local_offset(utc)
}
