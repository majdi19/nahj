//! Page 09 on the board: fixed widths (`لف` / `ضيّق`), the bit operations with a guarded shift, static buffers, the counters
//! (`عدّاد`) and the registers of `استخدم خطر`. Everything the page refuses on the board is an `A` error here.

use super::*;
use crate::stdlib::arduino::{COUNTER, COUNTER_UNITS, REG_READ, REG_WRITE};
use crate::stdlib::mem::{width_code, width_name, BITS_FNS, BIT_PREPS, FREE};

/// The libraries a board program may name with `استخدم` (nothing is imported: the words below just become legal).
pub(super) const LIBS: [&str; 3] = [w!(mod.bits), w!(mod.memory), w!(mod.danger)];
const ALLOC: &str = w!(lib.mem.alloc);

const HALT: usize = 7;
/// C++ helpers, written once and emitted only when used. `{T}` / `{U}` the signed / unsigned type, `{W}` its width, `{S}`
/// the name suffix (empty for 32 bits, `64` for the long variant).
const HELPERS: [&str; 8] = [
    "static {T} nahj_floordiv{S}({T} a, {T} b) { if (b == 0) nahj_halt(\"لا يمكنك القسمة على صفر\"); if (b == -1) return ({T})(({U})0 - ({U})a); {T} q = a / b; return ((a % b != 0) && ((a < 0) != (b < 0))) ? q - 1 : q; }",
    "static {T} nahj_mod{S}({T} a, {T} b) { if (b == 0) nahj_halt(\"لا يمكنك القسمة على صفر\"); if (b == -1) return 0; {T} r = a % b; return (r != 0 && ((r < 0) != (b < 0))) ? r + b : r; }",
    "static {T} nahj_ipow{S}({T} a, {T} b) { if (b < 0) nahj_halt(\"الأس سالب\"); {U} r = 1, x = ({U})a; while (b > 0) { if (b & 1) r *= x; x *= x; b >>= 1; } return ({T})r; }",
    "static {T} nahj_shl{S}({T} a, {T} n) { if (n < 0) nahj_halt(\"عدد خانات الإزاحة سالب\"); return n >= {W} ? 0 : ({T})(({U})a << n); }",
    "static {T} nahj_shr{S}({T} a, {T} n) { if (n < 0) nahj_halt(\"عدد خانات الإزاحة سالب\"); return n >= {W} ? (a < 0 ? -1 : 0) : a >> n; }",
    "static int32_t nahj_bitlen{S}({T} a) { {U} m = a < 0 ? ({U})0 - ({U})a : ({U})a; int32_t n = 0; while (m) { n++; m >>= 1; } return n; }",
    "static {T} nahj_narrow{S}({T} v, {T} lo, {T} hi) { if (v < lo || v > hi) nahj_halt(\"القيمة لا تسع في العرض المطلوب\"); return v; }",
    "static void nahj_halt(const char* m) { Serial.println(m); Serial.flush(); while (true) { delay(1000); } }",
];

/// One buffer of the program: a file-scope array (no heap), zeroed where it is defined, reached through a checked accessor.
#[derive(Clone, Copy)]
pub(super) struct BufInfo {
    w: u8,
    n: i64,
    id: usize,
}

fn c_elem(w: u8) -> String {
    format!("{}int{}_t", if w & 4 != 0 { "" } else { "u" }, 8u32 << (w & 3))
}

/// The type a value of this width has in the generated program: `ط32` and `ص64` need the long integer.
fn width_ty(w: u8) -> Ty {
    if w == 2 || w == 7 { Ty::Long } else { Ty::Int }
}

pub(super) fn render_helpers(need: &mut Vec<(usize, bool)>) -> String {
    // the stop helper first (the others call it), then the old order
    need.sort_by_key(|(i, wide)| (*i != HALT, *i, *wide));
    need.dedup();
    let mut s = String::new();
    for (i, wide) in need.iter() {
        let (t, u, w, suf) = if *wide { ("int64_t", "uint64_t", "64", "64") } else { ("int32_t", "uint32_t", "32", "") };
        s.push_str(&HELPERS[*i].replace("{T}", t).replace("{U}", u).replace("{W}", w).replace("{S}", suf));
        s.push('\n');
    }
    s
}

impl Gen {
    /// Marks a helper as used; returns the suffix of its name.
    pub(super) fn help(&mut self, idx: usize, wide: bool) -> &'static str {
        self.o.need.push((idx, wide));
        if matches!(idx, 0 | 1 | 2 | 3 | 4 | 6) {
            self.o.need.push((HALT, false));
        }
        if wide { "64" } else { "" }
    }

    pub(super) fn use_lib(&mut self, s: &Stmt, path: &[Ident]) {
        match path.first().and_then(|p| LIBS.iter().position(|l| fold(l) == fold(crate::words::canon(&p.name)))) {
            Some(i) if path.len() == 1 => self.libs[i] = true,
            _ => self.unsupported(s.span, w!(kw.use), concat!("المتاح على اللوحة فقط: ", w!(kw.use), " ", w!(mod.bits), "، ", w!(kw.use), " ", w!(mod.memory), "، ", w!(kw.use), " ", w!(mod.danger), ".")),
        }
    }

    /// The array declarations and their checked accessors (a bad position prints a message and stops).
    pub(super) fn render_bufs(&mut self) -> String {
        let mut s = String::new();
        let mut decls: Vec<BufInfo> = self.bufs.values().filter(|b| self.o.buf_ids.contains(&b.id)).copied().collect();
        decls.sort_by_key(|b| b.id);
        for b in decls {
            let (ct, id, n) = (c_elem(b.w), b.id, b.n);
            s.push_str(&format!(
                "static {ct} nahj_b{id}[{n}];\nstatic {ct}& nahj_b{id}_at(int32_t k) {{ if (k < 1 || k > {n}) nahj_halt(\"الموقع خارج حدود المخزن\"); return nahj_b{id}[k - 1]; }}\n"
            ));
        }
        s
    }

    /// A function that defines a buffer must not be able to reach itself: its buffer is one static array.
    pub(super) fn check_buffer_recursion(&mut self) {
        for (f, span) in std::mem::take(&mut self.buf_fns) {
            let (mut seen, mut todo) = (vec![f.clone()], vec![f.clone()]);
            let mut recursive = false;
            while let Some(cur) = todo.pop() {
                for (_, to) in self.calls.iter().filter(|(from, _)| *from == cur) {
                    recursive |= *to == f;
                    if !seen.contains(to) {
                        seen.push(to.clone());
                        todo.push(to.clone());
                    }
                }
            }
            if recursive {
                self.err("A009", span, format!("تستدعي الدالة «{f}» نفسها وتحتوي على مخزن. لا تسمح اللوحة بذلك لأن المخزن مصفوفة ثابتة واحدة."), "عرّف المخزن خارج الدالة التراجعية.");
            }
        }
    }

    fn buf_of(&self, e: &Expr) -> Option<BufInfo> {
        let ExprKind::Name(id) = &e.kind else { return None };
        self.bufs.get(&self.var_key(&id.name)?).copied()
    }

    fn int_val(&mut self, e: &Expr) -> (String, Ty) {
        let (c, t) = self.val(e);
        if !matches!(t, Ty::Int | Ty::Long) {
            self.err("A003", e.span, format!("هذه العملية تحتاج عددًا صحيحًا، لكن القيمة هنا {}.", t.ar()), concat!("استعمل «", w!(fn.int), "» لتحويل القيمة إلى عدد صحيح."));
            return (c, Ty::Int);
        }
        (c, t)
    }

    /// A width name: written directly as text, and not `ط64` (the board's biggest integer is 64 bits WITH a sign).
    fn width(&mut self, y: Option<&Expr>, span: Span) -> Option<u8> {
        let code = match y.map(|y| &y.kind) {
            Some(ExprKind::Str(p)) => match &p[..] {
                [StrPart::Text(t)] => width_code(t),
                _ => None,
            },
            _ => None,
        };
        let span = y.map_or(span, |y| y.span);
        match code {
            Some(3) => {
                self.err("A008", span, format!("العرض «{}» غير متاح على اللوحة. أكبر عرض لعدد صحيح فيها 64 بت بإشارة.", width_name(3)), format!("استعمل \"{}\" أو \"{}\".", width_name(7), width_name(2)));
                None
            }
            None => {
                self.err("A005", span, "اكتب اسم العرض هنا نصًا مباشرًا.", format!("مثال: \"{}\" أو \"{}\" أو \"{}\".", width_name(0), width_name(5), width_name(2)));
                None
            }
            c => c,
        }
    }

    /// `لف` (a cast chain: C wraps exactly like the page) or `ضيّق` (a checked value: message and stop when it does not fit).
    fn to_width(&mut self, a: String, ta: Ty, w: u8, narrow: bool) -> (String, Ty) {
        let rt = width_ty(w);
        if !narrow {
            return (format!("(({})({})({a}))", rt.c(), c_elem(w)), rt);
        }
        if w == 7 || (w == 6 && ta == Ty::Int) {
            return (format!("(({}){a})", rt.c()), rt);
        }
        let bits = 8u32 << (w & 3);
        let (lo, hi) = if w & 4 != 0 { (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1) } else { (0, (1i128 << bits) - 1) };
        let wide = ta == Ty::Long || rt == Ty::Long;
        let (s, l) = (self.help(6, wide), if wide { "LL" } else { "" });
        (format!("(({})nahj_narrow{s}({a}, {lo}{l}, {hi}{l}))", rt.c()), rt)
    }

    fn bits(&mut self, e: &Expr, id: &Ident, op: usize, x: Option<&Expr>, y: Option<&Expr>) -> (String, Ty) {
        let prep = BIT_PREPS[op];
        let (Some(x), true) = (x, prep.is_empty() || y.is_some()) else {
            self.err("A005", e.span, format!("ينقص الدالة «{}» قيمة{}.", id.name, if prep.is_empty() { String::new() } else { format!(" أو «{prep}»") }), concat!("راجع صيغتها في مكتبة ", w!(mod.bits), "."));
            return ("0".into(), Ty::Int);
        };
        let (a, ta) = self.int_val(x);
        if op <= 1 {
            return match self.width(y, e.span) {
                Some(w) => self.to_width(a, ta, w, op == 1),
                None => ("0".into(), Ty::Int),
            };
        }
        if op == 5 {
            return (format!("(~{a})"), ta);
        }
        if op == 9 {
            return (format!("nahj_bitlen{}({a})", self.help(5, ta == Ty::Long)), Ty::Int);
        }
        let (b, tb) = match y {
            Some(y) => self.int_val(y),
            None => ("0".into(), Ty::Int),
        };
        if op <= 4 {
            return (format!("({a} {} {b})", ["&", "|", "^"][op - 2]), join(ta, tb).unwrap_or(Ty::Int));
        }
        // shifts and `بت`: through the guarded helpers (a count >= the width is defined, a negative one stops)
        let s = self.help(if op == 6 { 3 } else { 4 }, ta == Ty::Long || tb == Ty::Long);
        let call = format!("nahj_sh{}{s}({a}, {b})", if op == 6 { "l" } else { "r" });
        if op == 8 {
            (format!("((int32_t)({call} & 1))"), Ty::Int)
        } else {
            (format!("(({}){call})", ta.c()), ta)
        }
    }

    fn need_lib(&mut self, lib: usize, id: &Ident) -> bool {
        if !self.libs[lib] {
            self.err("A002", id.span, format!("«{}» من مكتبة «{}» التي لم تستوردها.", id.name, LIBS[lib]), format!("اكتب في أول الملف {kw_use} {}", LIBS[lib], kw_use = w!(kw.use)));
        }
        self.libs[lib]
    }

    /// `ليكن م = احجز 16 من "ط8"`: the one place a buffer may come from. True when the statement was a buffer definition.
    pub(super) fn bind_buffer(&mut self, mutable: bool, name: &Ident, value: &Expr, out: &mut Vec<String>, ind: usize) -> bool {
        let ExprKind::Call { callee, args } = &value.kind else { return false };
        let ExprKind::Name(id) = &callee.kind else { return false };
        if self.fns.contains_key(&id.name) || fold(crate::words::canon(&id.name)) != fold(ALLOC) {
            return false;
        }
        if !self.need_lib(1, id) {
            return true;
        }
        let size = args.iter().find(|a| a.name.is_none()).map(|a| &a.value);
        let n = match size.map(|s| &s.kind) {
            Some(ExprKind::Int(n)) if *n >= 1 && *n <= i32::MAX as i64 => *n,
            _ => {
                self.err("A009", size.map_or(value.span, |s| s.span), "اكتب حجم المخزن على اللوحة عددًا ثابتًا (1 أو أكثر).", concat!("لا تدعم اللوحة الحجز وقت التشغيل. اكتب الحجم عددًا مثل ", w!(lib.mem.alloc), " 16 ", w!(kw.from), " \"ط8\""));
                return true;
            }
        };
        let wexp = args.iter().find(|a| a.name.as_ref().is_some_and(|x| x.name == wn!(kw.from))).map(|a| &a.value);
        let Some(w) = self.width(wexp, value.span) else { return true };
        if !self.scopes.last_mut().map_or(true, |sc| sc.insert(name.name.clone())) {
            self.err("A007", name.span, format!("«{}» معرّف سابقًا في الموضع نفسه.", name.name), "غيّر الاسم.");
            return true;
        }
        let key = vkey(&self.ctx, &name.name);
        if !self.buf_seen.insert(key.clone()) {
            self.err("A009", name.span, format!("يوجد مخزن آخر باسم «{}» في الدالة نفسها. لكل اسم على اللوحة مصفوفة ثابتة واحدة.", name.name), "اختر اسمًا مختلفًا للمخزن الثاني.");
            return true;
        }
        if !mutable {
            self.consts.insert(key.clone(), ());
        }
        let id = match self.bufs.get(&key) {
            Some(b) => b.id,
            None => {
                self.changed = true;
                self.bufs.values().len() + 1
            }
        };
        self.bufs.insert(key.clone(), BufInfo { w, n, id });
        self.vars.insert(key, Ty::Buf);
        self.o.buf_ids.push(id);
        self.o.need.push((HALT, false));
        if self.in_fn {
            self.buf_fns.push((self.ctx.clone(), value.span));
        }
        push(out, ind, format!("memset(nahj_b{id}, 0, sizeof(nahj_b{id})); // {}", name.name));
        true
    }

    /// The page-09 words of a call; `None` = not one of them.
    pub(super) fn low_call(&mut self, e: &Expr, id: &Ident, f: &str, args: &[Arg]) -> Option<(String, Ty)> {
        let find = |n: &str| args.iter().find(|a| a.name.as_ref().map(|x| x.name.as_str()) == Some(n)).map(|a| &a.value);
        let first = args.iter().find(|a| a.name.is_none()).map(|a| &a.value);
        let is = |name: &str| fold(name) == f;
        let zero = ("0".to_string(), Ty::Int);
        if let Some(op) = BITS_FNS.iter().position(|b| is(b.name)) {
            if !self.need_lib(0, id) {
                return Some(zero);
            }
            return Some(self.bits(e, id, op, first, find(BIT_PREPS[op])));
        }
        if is(ALLOC) {
            self.need_lib(1, id);
            self.err("A009", e.span, concat!("عرّف مخزن اللوحة في سطر «", w!(kw.let), "» مستقل."), concat!("مثال: ", w!(kw.let), " م = ", w!(lib.mem.alloc), " 16 ", w!(kw.from), " \"ط8\""));
            return Some(zero);
        }
        if is(FREE) {
            self.err("A009", e.span, concat!("«", w!(lib.mem.free), "» غير متاحة على اللوحة. المخزن مصفوفة ثابتة طوال تشغيل البرنامج."), "احذف السطر.");
            return Some((String::new(), Ty::Void));
        }
        if is(COUNTER) {
            let unit = match first.map(|x| &x.kind) {
                Some(ExprKind::Str(p)) => match &p[..] {
                    [StrPart::Text(t)] => COUNTER_UNITS.iter().position(|u| fold(u) == fold(t)),
                    _ => None,
                },
                _ => None,
            };
            let Some(unit) = unit else {
                self.err("A005", e.span, format!("تتطلب «{}» اسم العدّاد نصًا مثل \"{}\" أو \"{}\".", id.name, COUNTER_UNITS[0], COUNTER_UNITS[1]), concat!("مثال: ", w!(kw.let), " ز = ", w!(lib.arduino.counter), " \"", w!(ctx.milli), "\""));
                return Some(zero);
            };
            return Some((format!("((int64_t){}())", ["millis", "micros"][unit]), Ty::Long));
        }
        if is(REG_READ) || is(REG_WRITE) {
            if !self.need_lib(2, id) {
                return Some(zero);
            }
            let write = is(REG_WRITE);
            let allowed: &[&str] = if write { &[wn!(kw.in), wn!(kw.with)] } else { &[wn!(kw.with)] };
            let extra = args.iter().find(|a| a.name.as_ref().is_some_and(|n| !allowed.contains(&n.name.as_str())));
            if let Some(x) = extra {
                self.err("A005", x.value.span, format!("لا تقبل «{}» قيمة إضافية هنا.", id.name), format!("مثال: {REG_READ} 4660 مع \"ط32\"، أو: {REG_WRITE} 255 في 4660 مع \"ط32\""));
                return Some(zero);
            }
            let Some(w) = self.width(find(wn!(kw.with)), e.span) else { return Some(zero) };
            let Some(addr) = (if write { find(wn!(kw.in)) } else { first }) else {
                self.err("A005", e.span, format!("ينقص «{}» العنوان.", id.name), concat!("مثال: ", w!(lib.danger.write), " 255 ", w!(kw.in), " 4660 ", w!(kw.with), " \"ط32\""));
                return Some(zero);
            };
            // an address is written as it is (also above the 32-bit signed range), anything else is computed
            let ac = match &addr.kind {
                ExprKind::Int(n) if *n >= 0 && *n <= u32::MAX as i64 => format!("{n}{}", if *n > i32::MAX as i64 { "UL" } else { "" }),
                _ => self.int_val(addr).0,
            };
            let reg = format!("(*(volatile {}*)(uintptr_t)({ac}))", c_elem(w));
            if !write {
                return Some((format!("(({}){reg})", width_ty(w).c()), width_ty(w)));
            }
            let Some(v) = first else {
                self.err("A005", e.span, format!("تنقص «{}» القيمة.", id.name), concat!("مثال: ", w!(lib.danger.write), " 255 ", w!(kw.in), " 4660 ", w!(kw.with), " \"ط32\""));
                return Some(zero);
            };
            let (vc, vt) = self.int_val(v);
            let (vc, _) = self.to_width(vc, vt, w, true);
            return Some((format!("{reg} = ({}){vc}", c_elem(w)), Ty::Void));
        }
        // the list words, on a buffer only
        let element = id.name == crate::parser::INDEX_FN;
        let put = is(w!(fn.put)) || id.name == crate::parser::PUT_HIDDEN;
        let target = if element {
            first
        } else if is(w!(fn.item)) {
            find(wn!(kw.from))
        } else if put {
            find(wn!(kw.in))
        } else if is(w!(fn.count)) || is(w!(fn.len)) {
            first
        } else {
            None
        };
        let b = self.buf_of(target?)?;
        if is(w!(fn.count)) || is(w!(fn.len)) {
            return Some((b.n.to_string(), Ty::Int));
        }
        let second = args.iter().filter(|a| a.name.is_none()).nth(1).map(|a| &a.value);
        let Some(k) = (if put { find(wn!(kw.at)) } else if element { second } else { first }) else {
            self.err("A005", e.span, format!("ينقص «{}» الموقع.", id.name), concat!("مثال: ", w!(fn.item), " 1 ", w!(kw.from), " م، أو: ", w!(fn.put), " 5 ", w!(kw.in), " م ", w!(kw.at), " 1"));
            return Some(zero);
        };
        if matches!(&k.kind, ExprKind::Int(n) if *n < 1) || matches!(&k.kind, ExprKind::Unary { op: UnaryOp::Neg, .. }) {
            self.err("A009", k.span, "يبدأ موقع المخزن على اللوحة من 1. لا تدعم اللوحة العد من النهاية (الموقع السالب).", format!("اكتب الموقع من البداية، مثل {} للأخير.", b.n));
            return Some(zero);
        }
        if put && matches!(&target?.kind, ExprKind::Name(n) if self.var_key(&n.name).is_some_and(|k| self.consts.contains_key(&k))) {
            self.err("A007", target?.span, "هذا المخزن ثابت ولا يقبل الكتابة.", concat!("عرّفه بـ«", w!(kw.let), "» إن أردت تغييره."));
            return Some(zero);
        }
        let kc = self.int_arg(k, "الموقع");
        let at = format!("nahj_b{}_at({kc})", b.id);
        if !put {
            return Some((format!("(({}){at})", width_ty(b.w).c()), width_ty(b.w)));
        }
        let Some(v) = first else {
            self.err("A005", e.span, concat!("«", w!(fn.put), "» تفتقد القيمة."), concat!("مثال: ", w!(fn.put), " 5 ", w!(kw.in), " م ", w!(kw.at), " 1"));
            return Some(zero);
        };
        let (vc, vt) = self.int_val(v);
        let (vc, _) = self.to_width(vc, vt, b.w, true);
        Some((format!("{at} = ({}){vc}", c_elem(b.w)), Ty::Void))
    }
}
