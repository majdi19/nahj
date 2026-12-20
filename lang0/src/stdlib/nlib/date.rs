//! Native `datetime` (تاريخ): the dates as plain نهج structs, no Python objects.
//! `تقويم` (date: سنة شهر يوم), `موعد` (datetime: + ساعة دقيقة ثانية), `وقت` (time).
//! Microseconds are dropped. Not native: `timedelta` (مدة), `timezone` (منطقة), `tzinfo` (أساس), `UTC` (عالمي).

use std::rc::Rc;

use super::time::*;
use super::*;

pub static TABLE: &[(&str, Item)] = &[
    ("date", Item::F(date)),
    ("time", Item::F(time_of_day)),
    ("datetime", Item::F(datetime)),
    ("datetime.now", Item::F(now)),
    ("date.today", Item::F(today)),
    ("datetime.strptime", Item::F(strptime)),
    ("datetime.combine", Item::F(combine)),
    ("datetime.fromtimestamp", Item::F(from_timestamp)),
    ("date.fromordinal", Item::F(from_ordinal)),
    ("datetime.min", Item::K(|| moment(1, 1, 1, 0, 0, 0))),
    ("datetime.max", Item::K(|| moment(9999, 12, 31, 23, 59, 59))),
];

thread_local! {
    static DATE_T: Rc<TypeInfo> = struct_type("تقويم", &["سنة", "شهر", "يوم"]);
    static MOMENT_T: Rc<TypeInfo> = struct_type("موعد", &["سنة", "شهر", "يوم", "ساعة", "دقيقة", "ثانية"]);
    static TIME_T: Rc<TypeInfo> = struct_type("وقت", &["ساعة", "دقيقة", "ثانية"]);
}

fn ints_value(v: &[i64]) -> Vec<Value> {
    v.iter().map(|x| Value::Int(*x)).collect()
}

fn day(y: i64, m: i64, d: i64) -> Value {
    DATE_T.with(|t| make_struct(t, ints_value(&[y, m, d])))
}

fn moment(y: i64, m: i64, d: i64, h: i64, mi: i64, s: i64) -> Value {
    MOMENT_T.with(|t| make_struct(t, ints_value(&[y, m, d, h, mi, s])))
}

fn clock(h: i64, mi: i64, s: i64) -> Value {
    TIME_T.with(|t| make_struct(t, ints_value(&[h, mi, s])))
}

fn check_date(y: i64, m: i64, d: i64) -> Result<(), String> {
    if !(1..=9999).contains(&y) {
        return Err(format!("السنة {y} خارج المدى (من ١ إلى ٩٩٩٩)"));
    }
    if !(1..=12).contains(&m) {
        return Err(format!("يجب أن يكون الشهر {m} من ١ إلى ١٢"));
    }
    if d < 1 || d > days_in_month(y, m) {
        return Err(format!("اليوم {d} غير صالح في هذا الشهر (عدد أيامه {})", days_in_month(y, m)));
    }
    Ok(())
}

fn check_time(h: i64, mi: i64, s: i64) -> Result<(), String> {
    if !(0..24).contains(&h) || !(0..60).contains(&mi) || !(0..60).contains(&s) {
        return Err("الساعة من ٠ إلى ٢٣ والدقيقة والثانية من ٠ إلى ٥٩".into());
    }
    Ok(())
}

fn nth(a: &[Value], i: usize) -> Result<i64, String> {
    a.get(i).map(int).transpose().map(|x| x.unwrap_or(0))
}

fn date(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 3, 3)?;
    let (y, m, d) = (nth(a, 0)?, nth(a, 1)?, nth(a, 2)?);
    check_date(y, m, d)?;
    Ok(day(y, m, d))
}

fn time_of_day(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 0, 3)?;
    let (h, mi, s) = (nth(a, 0)?, nth(a, 1)?, nth(a, 2)?);
    check_time(h, mi, s)?;
    Ok(clock(h, mi, s))
}

fn datetime(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 3, 6)?;
    let (y, m, d, h, mi, s) = (nth(a, 0)?, nth(a, 1)?, nth(a, 2)?, nth(a, 3)?, nth(a, 4)?, nth(a, 5)?);
    check_date(y, m, d)?;
    check_time(h, mi, s)?;
    Ok(moment(y, m, d, h, mi, s))
}

fn local_now() -> Result<(i64, i64, i64, i64, i64, i64), String> {
    let s = now_unix()?.floor() as i64;
    Ok(civil_of_secs(s, local_offset_at(s)))
}

fn now(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 0, 0)?;
    let (y, m, d, h, mi, s) = local_now()?;
    Ok(moment(y, m, d, h, mi, s))
}

fn today(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 0, 0)?;
    let (y, m, d, ..) = local_now()?;
    Ok(day(y, m, d))
}

fn from_timestamp(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    let f = num(&a[0])?;
    if !f.is_finite() || f.abs() > 2.5e11 {
        return Err("الطابع الزمني الذي أعطيته بعيد جدًا عن الحاضر. أعطِ عدد ثوانٍ منذ عام 1970 ضمن مدى معقول.".into());
    }
    let s = f.floor() as i64;
    let (y, m, d, h, mi, sec) = civil_of_secs(s, local_offset_at(s));
    // الحد العلوي والسفلي متماثلان بالثواني، لكن السنة المسموحة من 1 إلى 9999 فقط
    if !(1..=9999).contains(&y) {
        return Err(format!("الوقت المعطى خارج المدى: السنة الناتجة {y} ليست بين 1 و9999. أعطِ عدد ثوانٍ منذ عام 1970 ضمن مدى التقويم."));
    }
    Ok(moment(y, m, d, h, mi, sec))
}

fn from_ordinal(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    let n = int(&a[0])?;
    if !(1..=3_652_059).contains(&n) {
        return Err("رقم اليوم خارج المدى المسموح، وهو من 1 إلى 3652059. اكتب رقم يوم بين 1 و3652059.".into());
    }
    let (y, m, d) = civil_from_days(n - 1 + days_from_civil(1, 1, 1));
    Ok(day(y, m, d))
}

fn strptime(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 2, 2)?;
    let p = parse_tm(text(&a[0])?, text(&a[1])?)?;
    let (y, m, d) = (p.y.unwrap_or(1900), p.mo.unwrap_or(1), p.d.unwrap_or(1));
    check_date(y, m, d)?;
    Ok(moment(y, m, d, p.h, p.mi, p.s))
}

fn fields(v: &Value, ty: &str) -> Result<Vec<i64>, String> {
    match v {
        Value::Struct(s) if s.ty.name == ty => s.fields.iter().map(int).collect(),
        o => Err(format!("هذه الدالة تحتاج قيمة من نوع {ty}، لكن القيمة التي أعطيتها من نوع {}. أعطِ الدالة قيمة من النوع المطلوب.", o.type_name())),
    }
}

fn combine(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 2, 2)?;
    let d = fields(&a[0], "تقويم")?;
    let t = fields(&a[1], "وقت")?;
    Ok(moment(d[0], d[1], d[2], t[0], t[1], t[2]))
}
