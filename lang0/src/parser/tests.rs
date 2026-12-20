use super::*;

fn p(src: &str) -> Program {
    match parse(src, FileId(0)) {
        Ok(p) => p,
        Err(ds) => panic!(
            "parse failed for {src:?}: {:?}",
            ds.iter().map(|d| (d.code, d.message.clone())).collect::<Vec<_>>()
        ),
    }
}

fn codes(src: &str) -> Vec<&'static str> {
    match parse(src, FileId(0)) {
        Ok(_) => panic!("expected parse error for {src:?}"),
        Err(ds) => ds.iter().map(|d| d.code).collect(),
    }
}

fn errs(src: &str) -> Vec<Diagnostic> {
    parse(src, FileId(0)).expect_err("expected parse error")
}

/// Parse one expression statement and return its S-expression.
fn ex(src: &str) -> String {
    let prog = p(src);
    assert_eq!(prog.stmts.len(), 1, "{src}");
    match &prog.stmts[0].kind {
        StmtKind::Expr(e) => sx(e),
        other => panic!("not an expr stmt: {other:?}"),
    }
}

/// The value of the only statement, a `ليكن`.
fn bound(src: &str) -> String {
    let prog = p(src);
    match &prog.stmts[0].kind {
        StmtKind::Bind { value, .. } => sx(value),
        other => panic!("not a binding: {other:?}"),
    }
}

/// The value of the last statement, a `ليكن`.
fn bound_last(src: &str) -> String {
    let prog = p(src);
    match &prog.stmts.last().expect("a statement").kind {
        StmtKind::Bind { value, .. } => sx(value),
        other => panic!("not a binding: {other:?}"),
    }
}

fn sx(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Int(n) => n.to_string(),
        ExprKind::BigInt(n) => n.to_string(),
        ExprKind::Float(f) => format!("{f:?}"),
        ExprKind::Bool(b) => b.to_string(),
        ExprKind::Name(i) => i.name.clone(),
        ExprKind::Str(parts) => {
            let v: Vec<String> = parts
                .iter()
                .map(|p| match p {
                    StrPart::Text(t) => format!("'{t}'"),
                    StrPart::Expr(e) => format!("${{{}}}", sx(e)),
                })
                .collect();
            format!("(str {})", v.join(" "))
        }
        ExprKind::List(v) => format!("(list{})", v.iter().map(|e| format!(" {}", sx(e))).collect::<String>()),
        ExprKind::Dict(v) => format!(
            "(dict{})",
            v.iter().map(|(k, v)| format!(" {}:{}", sx(k), sx(v))).collect::<String>()
        ),
        ExprKind::Unary { op, expr } => format!("({} {})", if *op == UnaryOp::Neg { "neg" } else { "not" }, sx(expr)),
        ExprKind::Binary { op, left, right } => {
            let o = match op {
                BinOp::Add => "+",
                BinOp::Sub => "-",
                BinOp::Mul => "*",
                BinOp::Div => "/",
                BinOp::IntDiv => "//",
                BinOp::Mod => "%",
                BinOp::Pow => "^",
                BinOp::Eq => "==",
                BinOp::NotEq => "!=",
                BinOp::Lt => "<",
                BinOp::LtEq => "<=",
                BinOp::Gt => ">",
                BinOp::GtEq => ">=",
                BinOp::And => "and",
                BinOp::Or => "or",
                BinOp::In => "in",
            };
            format!("({o} {} {})", sx(left), sx(right))
        }
        ExprKind::Call { callee, args } => {
            let mut v = vec![format!("call {}", sx(callee))];
            for a in args {
                v.push(match &a.name {
                    Some(n) => format!("{}={}", n.name, sx(&a.value)),
                    None => sx(&a.value),
                });
            }
            format!("({})", v.join(" "))
        }
        ExprKind::Field { object, name } => format!("(. {} {})", sx(object), name.name),
        ExprKind::Index { object, index } => format!("([] {} {})", sx(object), sx(index)),
        ExprKind::Try(e) => format!("(try {})", sx(e)),
        ExprKind::Cond { cond, then, other } => format!("(if {} {} {})", sx(cond), sx(then), sx(other)),
        ExprKind::Lambda { params, body } => format!(
            "(fn [{}] {})",
            params.iter().map(|p| p.name.clone()).collect::<Vec<_>>().join(" "),
            sx(body)
        ),
    }
}

fn first_kind(src: &str) -> StmtKind {
    p(src).stmts.into_iter().next().unwrap().kind
}

// ---------------------------------------------------------------------------
// expressions: literals, precedence
// ---------------------------------------------------------------------------

#[test]
fn literals() {
    assert_eq!(ex("اطبع 5"), "(call اطبع 5)");
    assert_eq!(ex("اطبع ٣٫٥"), "(call اطبع 3.5)");
    assert_eq!(ex("اطبع 3.5"), "(call اطبع 3.5)");
    assert_eq!(ex("اطبع صح و خطأ و غلط"), "(call اطبع true false false)");
    assert_eq!(ex("س"), "س");
    assert_eq!(ex("\"مرحبا\""), "(str 'مرحبا')");
    assert_eq!(ex("\"\""), "(str '')");
    assert_eq!(ex("لا شيء"), "لا_شيء");
}

#[test]
fn precedence_arith() {
    assert_eq!(ex("1 + 2 × 3"), "(+ 1 (* 2 3))");
    assert_eq!(ex("(1 + 2) * 3"), "(* (+ 1 2) 3)");
    assert_eq!(ex("1 - 2 - 3"), "(- (- 1 2) 3)");
    assert_eq!(ex("8 ÷ 4 // 2 % 3"), "(% (// (/ 8 4) 2) 3)");
}

#[test]
fn power_and_unary_minus() {
    assert_eq!(ex("-2^2"), "(neg (^ 2 2))");
    assert_eq!(ex("2^3^2"), "(^ 2 (^ 3 2))");
    assert_eq!(ex("2^-1"), "(^ 2 (neg 1))");
    assert_eq!(ex("- - 3"), "(neg (neg 3))");
    assert_eq!(ex("2 * -3"), "(* 2 (neg 3))");
}

#[test]
fn logic() {
    assert_eq!(ex("أ أو ب و ج"), "(or أ (and ب ج))");
    assert_eq!(ex("ليس أ و ب"), "(and (not أ) ب)");
    assert_eq!(ex("ليس أ يساوي ب"), "(not (== أ ب))");
    assert_eq!(ex("ليس ليس أ"), "(not (not أ))");
}

#[test]
fn comparison_words() {
    // a whole line `س يساوي …` assigns (قرارات/الحساب-بالكلمات.md): compare in brackets
    assert_eq!(ex("(العمر يساوي 18)"), "(== العمر 18)");
    assert_eq!(ex("(العمر تساوي 18)"), "(== العمر 18)");
    same("العمر = 18", &["العمر يساوي 18", "العمر تساوي 18"]);
    assert_eq!(ex("العمر لا يساوي 18"), "(!= العمر 18)");
    assert_eq!(ex("العمر لا تساوي 18"), "(!= العمر 18)");
    assert_eq!(ex("العمر أكبر من 18"), "(> العمر 18)");
    assert_eq!(ex("العمر أصغر من 18"), "(< العمر 18)");
    assert_eq!(ex("العمر لا يقل عن 18"), "(>= العمر 18)");
    assert_eq!(ex("العمر لا تقل عن 18"), "(>= العمر 18)");
    assert_eq!(ex("العمر لا يزيد عن 18"), "(<= العمر 18)");
    assert_eq!(ex("العمر لا تزيد عن 18"), "(<= العمر 18)");
    assert_eq!(ex("س ضمن القائمة"), "(in س القائمة)");
    // symbols too
    assert_eq!(ex("أ == ب"), "(== أ ب)");
    assert_eq!(ex("أ != ب"), "(!= أ ب)");
    assert_eq!(ex("أ < ب"), "(< أ ب)");
    assert_eq!(ex("أ > ب"), "(> أ ب)");
    assert_eq!(ex("أ <= ب"), "(<= أ ب)");
    assert_eq!(ex("أ >= ب"), "(>= أ ب)");
    // single-letter names before أكبر/أصغر are not applications
    assert_eq!(ex("س أكبر من ص + 1"), "(> س (+ ص 1))");
    assert_eq!(ex("س أصغر من 5 و ص أكبر من 2"), "(and (< س 5) (> ص 2))");
    assert_eq!(ex("علامة الطالب لا تقل عن 50"), "(>= (call علامة الطالب) 50)");
    assert_eq!(ex("علامة الطالب + 5 أكبر من 50"), "(> (+ (call علامة الطالب) 5) 50)");
}

#[test]
fn comparison_chain_is_error() {
    let ds = errs("أ أصغر من ب أصغر من ج");
    assert_eq!(ds.len(), 1);
    assert_eq!(ds[0].code, "P010");
    assert!(ds[0].help.is_some());
    assert_eq!(ds[0].suggestion.as_deref(), Some("أ أصغر من ب و ب أصغر من ج"));
    assert_eq!(codes("أ == ب == ج"), vec!["P010"]);
}

// ---------------------------------------------------------------------------
// the application rule
// ---------------------------------------------------------------------------

#[test]
fn application_basic() {
    assert_eq!(ex("اسم الطالب"), "(call اسم الطالب)");
    assert_eq!(ex("اسم صاحب الكتاب"), "(call اسم (call صاحب الكتاب))");
    assert_eq!(ex("مضروب 5"), "(call مضروب 5)");
    assert_eq!(ex("اسأل \"ما اسمك؟\""), "(call اسأل (str 'ما اسمك؟'))");
    assert_eq!(ex("مضروب ن - 1"), "(- (call مضروب ن) 1)");
    assert_eq!(ex("مضروب (ن - 1)"), "(call مضروب (- ن 1))");
    assert_eq!(ex("ن × مضروب (ن - 1)"), "(* ن (call مضروب (- ن 1)))");
    assert_eq!(ex("أكبر العلامات"), "(call أكبر العلامات)");
    assert_eq!(ex("عدد س"), "(call عدد س)");
}

#[test]
fn article_names_are_never_heads() {
    // `الاسم "x"` is not an application: the parser reports it (P023)
    assert_eq!(codes("الاسم \"x\""), vec!["P023"]);
    // but they work as arguments and operands
    assert_eq!(ex("اسم الطالب"), "(call اسم الطالب)");
    assert_eq!(ex("الطالب"), "الطالب");
    assert_eq!(ex("الاسم + الكنية"), "(+ الاسم الكنية)");
}

#[test]
fn single_letters_and_plain_names() {
    assert_eq!(ex("س"), "س");
    assert_eq!(ex("س + ص"), "(+ س ص)");
    assert_eq!(ex("س × ص"), "(* س ص)");
    assert_eq!(ex("س ص"), "(call س ص)");
}

#[test]
fn application_keyword_args() {
    assert_eq!(ex("ف صح"), "(call ف true)");
    assert_eq!(ex("ف قائمة 1 و 2"), "(call ف (list 1 2))");
    assert_eq!(ex("ف نجاح 5"), "(call ف (call نجاح 5))");
    assert_eq!(ex("ف حاول س"), "(call ف (try س))");
    assert_eq!(ex("ف لا شيء"), "(call ف لا_شيء)");
}

#[test]
fn prepositional_args() {
    assert_eq!(ex("كافئ المتأخر مع 5"), "(call كافئ المتأخر مع=5)");
    assert_eq!(ex("أضف الطالب إلى الطلاب"), "(call أضف الطالب إلى=الطلاب)");
    assert_eq!(ex("أضف الطالب الى الطلاب"), "(call أضف الطالب إلى=الطلاب)");
    assert_eq!(ex("ضع 3 في ق عند \"ج\""), "(call ضع 3 في=ق عند=(str 'ج'))");
    assert_eq!(ex("عشوائي من 1 إلى 10"), "(call عشوائي من=1 إلى=10)");
    assert_eq!(ex("طبّق ضعف على 5"), "(call طبق ضعف على=5)");
    assert_eq!(ex("قسّم س عند \"،\""), "(call قسم س عند=(str '،'))");
    assert_eq!(ex("احذف 2 من القائمة"), "(call احذف 2 من=القائمة)");
    // a prepositional value is an atom or an application: the arithmetic applies to the whole application
    assert_eq!(ex("اطبع زد س مع 1 + 2"), "(call اطبع (+ (call زد س مع=1) 2))");
    assert_eq!(bound("ليكن ن = زد س مع 1 + 2"), "(+ (call زد س مع=1) 2)");
    assert_eq!(ex("زد س مع (1 + 2)"), "(call زد س مع=(+ 1 2))");
    assert_eq!(ex("زد س مع -1"), "(call زد س مع=(neg 1))");
    // an inner head takes only the empty slots of its own; the others, and every one after an unknown head, go outward
    assert_eq!(ex("كافئ علامة الطالب مع 5"), "(call كافئ (call علامة الطالب) مع=5)");
    assert_eq!(ex("أضف عنصر 1 من س إلى ق"), "(call أضف (call عنصر 1 من=س) إلى=ق)");
    assert_eq!(ex("طول قيمة \"ب\" من قيمة \"أ\" من د"), "(call طول (call قيمة (str 'ب') من=(call قيمة (str 'أ') من=د)))");
    assert_eq!(ex("احذف عنصر 1 من س من ق"), "(call احذف (call عنصر 1 من=س) من=ق)");
    assert_eq!(ex("أضف س إلى ق مع 1 و ص"), "(and (call أضف س إلى=ق مع=1) ص)");
}

/// The prepositions are the delimiters of the arguments, and arithmetic and comparison bind tighter than they do.
#[test]
fn closed_arguments() {
    // the first argument, or one after a preposition, that is followed by an operator and then by a preposition of its head
    assert_eq!(ex("أضف س * 10 إلى ق"), "(call أضف (* س 10) إلى=ق)");
    assert_eq!(ex("ضع ك + 3 في صندوق عند \"ماء\""), "(call ضع (+ ك 3) في=صندوق عند=(str 'ماء'))");
    assert_eq!(ex("أضف س > 3 إلى نتائج"), "(call أضف (> س 3) إلى=نتائج)");
    assert_eq!(ex("أضف س أكبر من 3 إلى نتائج"), "(call أضف (> س 3) إلى=نتائج)");
    assert_eq!(ex("أضف س + مضروب ن إلى ق"), "(call أضف (+ س (call مضروب ن)) إلى=ق)");
    assert_eq!(ex("ضع 0 في ق + 1 عند ي"), "(call ضع 0 في=(+ ق 1) عند=ي)");
    assert_eq!(ex("ضع س * 2 في ق عند ي + 1"), "(call ضع (* س 2) في=ق عند=(+ ي 1))");
    assert_eq!(ex("عشوائي من 1 + 1 إلى 10"), "(call عشوائي من=(+ 1 1) إلى=10)");
    // the last argument of a head that is a whole statement reaches to its end
    assert_eq!(ex("ضع 0 في ق عند ي + 1"), "(call ضع 0 في=ق عند=(+ ي 1))");
    assert_eq!(ex("ضع 0 في ق عند ي * 2 + 1"), "(call ضع 0 في=ق عند=(+ (* ي 2) 1))");
    assert_eq!(ex("زد س مع 1 + 2"), "(call زد س مع=(+ 1 2))");
    // inside a larger expression the last argument is still an atom or an application
    assert_eq!(ex("اطبع قيمة \"أ\" من د + 1"), "(call اطبع (+ (call قيمة (str 'أ') من=د) 1))");
    assert_eq!(ex("اطبع ضع 0 في ق عند ي + 1"), "(call اطبع (+ (call ضع 0 في=ق عند=ي) 1))");
    assert_eq!(bound("ليكن ك = قيمة \"أ\" من د + 1"), "(+ (call قيمة (str 'أ') من=د) 1)");
    assert_eq!(ex("مضروب ن - 1"), "(- (call مضروب ن) 1)");
    assert_eq!(ex("طول ق + 1 أكبر من 3"), "(> (+ (call طول ق) 1) 3)");
    assert_eq!(ex("اطبع قيمة \"أ\" من د أكبر من 3"), "(call اطبع (> (call قيمة (str 'أ') من=د) 3))");
    assert_eq!(bound("ليكن ك = قيمة \"أ\" من د أكبر من 3"), "(> (call قيمة (str 'أ') من=د) 3)");
    // an inner head closes its own argument too
    assert_eq!(ex("اطبع يبدأ س + 1 مع ص"), "(call اطبع (call يبدأ (+ س 1) مع=ص))");
    assert_eq!(ex("اطبع أضف يبدأ س + 1 مع ص إلى ق"), "(call اطبع (call أضف (call يبدأ (+ س 1) مع=ص) إلى=ق))");
    // a head that does not take the preposition (or an unknown one) never extends
    assert_eq!(codes("ف س * 10 إلى ق"), vec!["P001"]);
    assert_eq!(codes("أضف س * 10 من ق"), vec!["P001"]);
    assert_eq!(codes("طول س * 10 إلى ق"), vec!["P001"]);
}

#[test]
fn fallback_on_failure() {
    assert_eq!(
        ex("صحيح اسأل \"كم؟\" عند الفشل 0"),
        "(call %عند_الفشل (call صحيح (call اسأل (str 'كم؟'))) 0)"
    );
    assert_eq!(ex("س عند الفشل 5 + 1"), "(+ (call %عند_الفشل س 5) 1)");
    assert_eq!(ex("ليكن_س"), "ليكن_س");
}

#[test]
fn relative_clauses() {
    assert_eq!(
        ex("العلامات التي لا تقل عن 80"),
        "(call %صفي العلامات (fn [%ع] (>= %ع 80)))"
    );
    assert_eq!(
        ex("عدد العلامات التي لا تقل عن 80"),
        "(call عدد (call %صفي العلامات (fn [%ع] (>= %ع 80))))"
    );
    assert_eq!(
        ex("الطلاب الذين ناجح"),
        "(call %صفي الطلاب (fn [%ع] (call ناجح %ع)))"
    );
    assert_eq!(ex("الأرقام التي أكبر من 3"), "(call %صفي الأرقام (fn [%ع] (> %ع 3)))");
    assert_eq!(ex("الأرقام التي تساوي 3"), "(call %صفي الأرقام (fn [%ع] (== %ع 3)))");
    assert_eq!(ex("الأرقام اللواتي لا يزيد عن 3"), "(call %صفي الأرقام (fn [%ع] (<= %ع 3)))");
    assert_eq!(ex("الأرقام اللتي ضمن س"), "(call %صفي الأرقام (fn [%ع] (in %ع س)))");
    // attaches to the nearest noun phrase
    assert_eq!(
        ex("مجموع العلامات التي لا تقل عن 80"),
        "(call مجموع (call %صفي العلامات (fn [%ع] (>= %ع 80))))"
    );
    assert_eq!(codes("الأرقام التي"), vec!["P001"]);
}

// ---------------------------------------------------------------------------
// literals: list, dict, constructor, lambda, نجاح/فشل/حاول
// ---------------------------------------------------------------------------

#[test]
fn list_literals() {
    assert_eq!(ex("قائمة 1 و 2 و 3"), "(list 1 2 3)");
    assert_eq!(ex("قائمة فارغة"), "(list)");
    assert_eq!(ex("قائمة \"أ\" و س + 1 و عدد ق"), "(list (str 'أ') (+ س 1) (call عدد ق))");
    assert_eq!(ex("قائمة 70 و 85 و 92 و 60"), "(list 70 85 92 60)");
    // the comma is an exact synonym of «و» between items (Arabic and Latin spellings)
    assert_eq!(ex("قائمة 70، 85، 90 و 55"), ex("قائمة 70 و 85 و 90 و 55"));
    assert_eq!(ex("قائمة 70, 85, 90"), "(list 70 85 90)");
    assert_eq!(ex("قائمة (أ و ب)، ج"), "(list (and أ ب) ج)");
    // `و` inside parentheses is logical AND again
    assert_eq!(ex("قائمة (أ و ب) و ج"), "(list (and أ ب) ج)");
}

#[test]
fn vertical_list() {
    let src = "ليكن ق = قائمة\n    1\n    2 و 3\n    س + 1\nاطبع ق\n";
    let prog = p(src);
    assert_eq!(prog.stmts.len(), 2);
    let StmtKind::Bind { value, .. } = &prog.stmts[0].kind else { panic!() };
    assert_eq!(sx(value), "(list 1 2 3 (+ س 1))");
    // nested vertical + trailing statement
    let src = "اطبع قائمة\n    1\n    2\nاطبع 3\n";
    assert_eq!(p(src).stmts.len(), 2);
    // alone, the word is the empty list (the vertical form needs its indented lines)
    assert_eq!(sx(&match &p("ليكن ق = قائمة\n").stmts[0].kind { StmtKind::Bind { value, .. } => value.clone(), _ => panic!() }), "(list)");
}

#[test]
fn dict_literals() {
    assert_eq!(ex("قاموس \"أ\" هو 1 و \"ب\" هو 2"), "(dict (str 'أ'):1 (str 'ب'):2)");
    assert_eq!(ex("قاموس فارغ"), "(dict)");
    assert_eq!(ex("قاموس س هو ص"), "(dict س:ص)");
    let src = "ليكن ق = قاموس\n    \"أ\" هو 1\n    \"ب\" هو 2 و \"ج\" هو 3\nاطبع ق\n";
    let prog = p(src);
    assert_eq!(prog.stmts.len(), 2);
    let StmtKind::Bind { value, .. } = &prog.stmts[0].kind else { panic!() };
    assert_eq!(sx(value), "(dict (str 'أ'):1 (str 'ب'):2 (str 'ج'):3)");
    assert_eq!(codes("قاموس \"أ\" 1"), vec!["P001"]);
}

#[test]
fn constructors() {
    assert_eq!(
        ex("طالب له اسم \"عمر\" و علامة 48"),
        "(call طالب اسم=(str 'عمر') علامة=48)"
    );
    assert_eq!(ex("دائرة لها نق 2"), "(call دائرة نق=2)");
    assert_eq!(ex("مستطيل له عرض س + 1 و طول 3"), "(call مستطيل عرض=(+ س 1) طول=3)");
    assert_eq!(
        ex("قائمة طالب له اسم \"أ\" و علامة 1 و طالب له اسم \"ب\" و علامة 2"),
        "(list (call طالب اسم=(str 'أ') علامة=1) (call طالب اسم=(str 'ب') علامة=2))"
    );
    assert_eq!(
        ex("اطبع طالب له اسم \"أ\" و علامة 1"),
        "(call اطبع (call طالب اسم=(str 'أ') علامة=1))"
    );
    assert_eq!(codes("طالب له اسم"), vec!["P001"]);
}

#[test]
fn lambdas() {
    assert_eq!(ex("رقم يعطي الرقم × 2"), "(fn [رقم] (* الرقم 2))");
    assert_eq!(ex("طبّق (رقم يعطي الرقم × 2) على 5"), "(call طبق (fn [رقم] (* الرقم 2)) على=5)");
    assert_eq!(ex("حوّل الأرقام إلى رقم يعطي الرقم + 1"), "(call حول الأرقام إلى=(fn [رقم] (+ الرقم 1)))");
}

#[test]
fn success_failure_try() {
    assert_eq!(ex("نجاح 5"), "(call نجاح 5)");
    assert_eq!(ex("فشل \"سبب\""), "(call فشل (str 'سبب'))");
    assert_eq!(ex("حاول اقرأ \"ملف.txt\""), "(try (call اقرأ (str 'ملف.txt')))");
    assert_eq!(ex("حاول صحيح اسأل \"كم؟\""), "(try (call صحيح (call اسأل (str 'كم؟'))))");
    assert_eq!(codes("نجاح"), vec!["P001"]);
}

#[test]
fn string_interpolation() {
    assert_eq!(ex("\"أهلا {الاسم}!\""), "(str 'أهلا ' ${الاسم} '!')");
    assert_eq!(ex("\"{علامة الطالب + 1}\""), "(str ${(+ (call علامة الطالب) 1)})");
    assert_eq!(ex("\"{{حرفي}}\""), "(str '{حرفي}')");
    assert_eq!(ex("\"س = {س}، ص = {ص}\""), "(str 'س = ' ${س} '، ص = ' ${ص})");
}

#[test]
fn interpolation_spans_are_absolute() {
    let src = "اطبع \"أهلا {الاسم}\"";
    let prog = p(src);
    let StmtKind::Expr(e) = &prog.stmts[0].kind else { panic!() };
    let ExprKind::Call { args, .. } = &e.kind else { panic!() };
    let ExprKind::Str(parts) = &args[0].value.kind else { panic!() };
    let StrPart::Expr(inner) = &parts[1] else { panic!() };
    assert_eq!(&src[inner.span.start as usize..inner.span.end as usize], "الاسم");
}

#[test]
fn interpolation_errors() {
    assert_eq!(codes("اطبع \"{}\""), vec!["P012"]);
    assert_eq!(codes("اطبع \"{ }\""), vec!["P012"]);
    assert_eq!(codes("اطبع \"{1 +}\""), vec!["P001"]);
    assert_eq!(codes("اطبع \"{٣س}\""), vec!["L004"]);
}

#[test]
fn expr_spans_cover_source() {
    let src = "ليكن ن = كافئ المتأخر مع 5 + 1";
    let prog = p(src);
    let StmtKind::Bind { value, .. } = &prog.stmts[0].kind else { panic!() };
    assert_eq!(&src[value.span.start as usize..value.span.end as usize], "كافئ المتأخر مع 5 + 1");
    let st = &prog.stmts[0].span;
    assert_eq!(&src[st.start as usize..st.end as usize], src);
    let prog = p("(1 + 2) * 3");
    let StmtKind::Expr(e) = &prog.stmts[0].kind else { panic!() };
    let ExprKind::Binary { left, .. } = &e.kind else { panic!() };
    assert_eq!((left.span.start, left.span.end), (0, "(1 + 2)".len() as u32));
    let src = "اطبع \"أ\" و س";
    let prog = p(src);
    let sp = prog.stmts[0].span;
    assert_eq!(&src[sp.start as usize..sp.end as usize], src);
}

// ---------------------------------------------------------------------------
// statements (one test per SYNTAX.md table row)
// ---------------------------------------------------------------------------

#[test]
fn row_let_and_const() {
    match first_kind("ليكن عمر = 18") {
        StmtKind::Bind { mutable, name, ty, value } => {
            assert!(mutable);
            assert_eq!(name.name, "عمر");
            assert!(ty.is_none());
            assert_eq!(sx(&value), "18");
        }
        k => panic!("{k:?}"),
    }
    match first_kind("ثابت ط = 3.14") {
        StmtKind::Bind { mutable, name, .. } => {
            assert!(!mutable);
            assert_eq!(name.name, "ط");
        }
        k => panic!("{k:?}"),
    }
}

#[test]
fn row_assign() {
    // a name nothing defines: the line defines it (parser/implicit.rs)
    match first_kind("عمر = 19") {
        StmtKind::Bind { mutable, name, value, .. } => {
            assert!(mutable);
            assert_eq!(name.name, "عمر");
            assert_eq!(sx(&value), "19");
        }
        k => panic!("{k:?}"),
    }
    match first_kind("العمر = العمر + 1") {
        StmtKind::Assign { target, .. } => assert_eq!(sx(&target), "العمر"),
        k => panic!("{k:?}"),
    }
    match first_kind("علامة الطالب = علامة الطالب + النقاط") {
        StmtKind::Assign { target, value, .. } => {
            assert_eq!(sx(&target), "(call علامة الطالب)");
            assert_eq!(sx(&value), "(+ (call علامة الطالب) النقاط)");
        }
        k => panic!("{k:?}"),
    }
    match first_kind("اسم صاحب الكتاب = \"س\"") {
        StmtKind::Assign { target, .. } => assert_eq!(sx(&target), "(call اسم (call صاحب الكتاب))"),
        k => panic!("{k:?}"),
    }
    assert_eq!(codes("5 = س"), vec!["P009"]);
    assert_eq!(codes("س + 1 = 3"), vec!["P009"]);
    assert_eq!(codes("قائمة 1 = 3"), vec!["P009"]);
    assert_eq!(codes("أضف س إلى ق = 3"), vec!["P009"]);
}

#[test]
fn row_say() {
    assert_eq!(ex("اطبع"), "(call اطبع)");
    assert_eq!(ex("اطبع 5"), "(call اطبع 5)");
    assert_eq!(ex("اطبع \"أهلا يا\" و الاسم"), "(call اطبع (str 'أهلا يا') الاسم)");
    assert_eq!(ex("اطبع اسم الطالب و علامة الطالب"), "(call اطبع (call اسم الطالب) (call علامة الطالب))");
    assert_eq!(ex("اطبع \"المعدل:\" و متوسط العلامات"), "(call اطبع (str 'المعدل:') (call متوسط العلامات))");
    // inside parentheses `و` is AND
    assert_eq!(ex("اطبع (أ و ب)"), "(call اطبع (and أ ب))");
    // prepositions are allowed in items
    assert_eq!(ex("اطبع قيمة \"أ\" من ق"), "(call اطبع (call قيمة (str 'أ') من=ق))");
}

#[test]
fn row_if() {
    let src = "إذا س أكبر من 0\n    اطبع 1\nوإلا إذا س أصغر من 0\n    اطبع 2\nوإلا إذا س يساوي 0\n    اطبع 3\nوإلا\n    اطبع 4\n";
    match first_kind(src) {
        StmtKind::If { branches, else_block } => {
            assert_eq!(branches.len(), 3);
            assert!(branches.iter().all(|(_, b)| b.len() == 1));
            assert_eq!(else_block.unwrap().len(), 1);
        }
        k => panic!("{k:?}"),
    }
    // if without else followed by a statement
    let prog = p("إذا ص\n    اطبع 1\nاطبع 2\n");
    assert_eq!(prog.stmts.len(), 2);
    // condition with و (logical AND)
    match first_kind("إذا أ و ب\n    اطبع 1\n") {
        StmtKind::If { branches, .. } => assert_eq!(sx(&branches[0].0), "(and أ ب)"),
        k => panic!("{k:?}"),
    }
}

#[test]
fn row_while() {
    match first_kind("طالما س أصغر من 10\n    س = س + 1\n    إذا س يساوي 5\n        تابع\n    إذا س يساوي 8\n        توقف\n") {
        StmtKind::While { cond, body, .. } => {
            assert_eq!(sx(&cond), "(< س 10)");
            assert_eq!(body.len(), 3);
            let StmtKind::If { branches, .. } = &body[1].kind else { panic!() };
            assert!(matches!(branches[0].1[0].kind, StmtKind::Continue));
            let StmtKind::If { branches, .. } = &body[2].kind else { panic!() };
            assert!(matches!(branches[0].1[0].kind, StmtKind::Break));
        }
        k => panic!("{k:?}"),
    }
}

#[test]
fn row_repeat() {
    for kw in ["مرات", "مرة"] {
        match first_kind(&format!("كرر 3 {kw}\n    اطبع \"أ\"\n")) {
            StmtKind::For { var, iter, body, .. } => {
                assert_eq!(var.name, "%_");
                assert_eq!(sx(&iter), "(call %مدى_شامل 1 3)");
                assert_eq!(body.len(), 1);
            }
            k => panic!("{k:?}"),
        }
    }
    match first_kind("كرر عدد س + 1 مرات\n    اطبع 1\n") {
        StmtKind::For { iter, .. } => assert_eq!(sx(&iter), "(call %مدى_شامل 1 (+ (call عدد س) 1))"),
        k => panic!("{k:?}"),
    }
    assert_eq!(codes("كرر 3\n    اطبع 1\n"), vec!["P001"]);
}

#[test]
fn row_for() {
    match first_kind("لكل طالب في الطلاب\n    اطبع الطالب\n") {
        StmtKind::For { var, iter, body, .. } => {
            assert_eq!(var.name, "طالب");
            assert_eq!(sx(&iter), "الطلاب");
            assert_eq!(body.len(), 1);
        }
        k => panic!("{k:?}"),
    }
    match first_kind("لكل رقم من 1 إلى 10\n    اطبع الرقم\n") {
        StmtKind::For { var, iter, .. } => {
            assert_eq!(var.name, "رقم");
            assert_eq!(sx(&iter), "(call %مدى_شامل 1 10)");
        }
        k => panic!("{k:?}"),
    }
    match first_kind("لكل رقم من س إلى عدد ق - 1\n    اطبع الرقم\n") {
        StmtKind::For { iter, .. } => assert_eq!(sx(&iter), "(call %مدى_شامل س (- (call عدد ق) 1))"),
        k => panic!("{k:?}"),
    }
    match first_kind("لكل رقم في الأرقام التي لا تقل عن 3\n    اطبع الرقم\n") {
        StmtKind::For { iter, .. } => assert_eq!(sx(&iter), "(call %صفي الأرقام (fn [%ع] (>= %ع 3)))"),
        k => panic!("{k:?}"),
    }
    assert_eq!(codes("لكل س ق\n    اطبع 1\n"), vec!["P001"]);
}

#[test]
fn row_return_break_continue() {
    match first_kind("عرّف ف\n    أرجع\n") {
        StmtKind::Fn(f) => assert!(matches!(f.body[0].kind, StmtKind::Return(None))),
        k => panic!("{k:?}"),
    }
    match first_kind("عرّف ف\n    ارجع 5 + 1\n") {
        StmtKind::Fn(f) => assert!(matches!(f.body[0].kind, StmtKind::Return(Some(_)))),
        k => panic!("{k:?}"),
    }
    assert!(matches!(first_kind("توقف"), StmtKind::Break));
    assert!(matches!(first_kind("تابع"), StmtKind::Continue));
}

#[test]
fn row_define() {
    match first_kind("عرّف رحّب اسم مع تحية = \"أهلا\" إلى مكان\n    اطبع تحية و اسم\n") {
        StmtKind::Fn(f) => {
            assert!(!f.mutating);
            assert!(!f.public);
            assert_eq!(f.name.name, "رحب");
            assert_eq!(f.params.len(), 3);
            assert_eq!(f.params[0].prep, None);
            assert_eq!(f.params[0].name.name, "اسم");
            assert_eq!(f.params[1].prep.as_deref(), Some("مع"));
            assert!(f.params[1].default.is_some());
            assert_eq!(f.params[2].prep.as_deref(), Some("إلى"));
            assert!(f.params[2].default.is_none());
            assert_eq!(f.body.len(), 1);
        }
        k => panic!("{k:?}"),
    }
    // first param optional
    match first_kind("عرّف سلام\n    اطبع \"سلام\"\n") {
        StmtKind::Fn(f) => assert!(f.params.is_empty()),
        k => panic!("{k:?}"),
    }
    // only a prep param
    match first_kind("عرّف عشوائي من أ إلى ب\n    أرجع أ\n") {
        StmtKind::Fn(f) => {
            assert_eq!(f.params.len(), 2);
            assert_eq!(f.params[0].prep.as_deref(), Some("من"));
        }
        k => panic!("{k:?}"),
    }
    match first_kind("عرف مضروب ن\n    إذا ن لا يزيد عن 1\n        أرجع 1\n    أرجع ن × مضروب (ن - 1)\n") {
        StmtKind::Fn(f) => assert_eq!(f.body.len(), 2),
        k => panic!("{k:?}"),
    }
}

#[test]
fn row_modify() {
    match first_kind("عدّل رتّب ق\n    اطبع 1\n") {
        StmtKind::Fn(f) => {
            assert!(f.mutating);
            assert_eq!(f.params.len(), 1);
        }
        k => panic!("{k:?}"),
    }
    match first_kind("عدّل أضف ق مع قيمة\n    اطبع 1\n") {
        StmtKind::Fn(f) => assert_eq!(f.params[1].prep.as_deref(), Some("مع")),
        k => panic!("{k:?}"),
    }
}

#[test]
fn row_struct_type() {
    match first_kind("نوع طالب له اسم و علامة\n") {
        StmtKind::Type(t) => {
            assert_eq!(t.name.name, "طالب");
            assert_eq!(t.fields.iter().map(|f| f.name.name.as_str()).collect::<Vec<_>>(), ["اسم", "علامة"]);
            assert!(t.fields.iter().all(|f| f.ty.is_none() && f.default.is_none()));
            assert!(t.methods.is_empty());
        }
        k => panic!("{k:?}"),
    }
    match first_kind("نوع طالب لها اسم\n") {
        StmtKind::Type(t) => assert_eq!(t.fields.len(), 1),
        k => panic!("{k:?}"),
    }
    let src = "نوع طالب له اسم و علامة\n    عرّف ناجح\n        أرجع علامة الطالب لا تقل عن 50\n    عدّل كافئ مع نقاط\n        علامة الطالب = علامة الطالب + النقاط\nاطبع 1\n";
    let prog = p(src);
    assert_eq!(prog.stmts.len(), 2);
    let StmtKind::Type(t) = &prog.stmts[0].kind else { panic!() };
    assert_eq!(t.methods.len(), 2);
    assert!(!t.methods[0].mutating && !t.methods[0].def.mutating);
    assert!(t.methods[1].mutating && t.methods[1].def.mutating);
    assert_eq!(t.methods[1].def.name.name, "كافئ");
    assert_eq!(t.methods[1].def.params[0].prep.as_deref(), Some("مع"));
    assert_eq!(codes("نوع طالب\n"), vec!["P001"]);
}

#[test]
fn row_enum_type() {
    match first_kind("نوع شكل إما دائرة لها نق أو مستطيل له عرض و طول أو نقطة\n") {
        StmtKind::Enum(e) => {
            assert_eq!(e.name.name, "شكل");
            assert_eq!(e.variants.len(), 3);
            assert_eq!(e.variants[0].fields.len(), 1);
            assert_eq!(e.variants[0].fields[0].name.name, "نق");
            assert_eq!(e.variants[1].fields.len(), 2);
            assert!(e.variants[2].fields.is_empty());
        }
        k => panic!("{k:?}"),
    }
    // vertical form
    match first_kind("نوع لون إما\n    أحمر\n    أخضر\n    مخصص له درجة\n") {
        StmtKind::Enum(e) => {
            assert_eq!(e.variants.len(), 3);
            assert_eq!(e.variants[2].fields.len(), 1);
        }
        k => panic!("{k:?}"),
    }
}

#[test]
fn row_match() {
    let src = "حسب الشكل\n    حالة دائرة\n        اطبع نق الشكل\n    حالة مستطيل\n        اطبع 2\n    وإلا\n        اطبع 3\n";
    match first_kind(src) {
        StmtKind::Match { scrutinee, arms } => {
            assert_eq!(sx(&scrutinee), "الشكل");
            assert_eq!(arms.len(), 3);
            assert!(matches!(&arms[0].pattern, Pattern::Name(i) if i.name == "دائرة"));
            assert!(matches!(&arms[2].pattern, Pattern::Wildcard(_)));
            assert_eq!(arms[2].body.len(), 1);
        }
        k => panic!("{k:?}"),
    }
}

#[test]
fn row_patterns() {
    let src = "حسب ق\n    حالة 5\n        اطبع 1\n    حالة -5\n        اطبع 1\n    حالة 2.5\n        اطبع 1\n    حالة -2.5\n        اطبع 1\n    حالة \"نص\"\n        اطبع 1\n    حالة صح\n        اطبع 1\n    حالة خطأ\n        اطبع 1\n    حالة لا شيء\n        اطبع 1\n    حالة نجاح س\n        اطبع 1\n    حالة فشل سبب\n        اطبع 1\n    حالة بعض ع\n        اطبع 1\n    حالة دائرة د\n        اطبع 1\n    حالة أحمر\n        اطبع 1\n    حالة _\n        اطبع 1\n    حالة مربع _\n        اطبع 1\n";
    match first_kind(src) {
        StmtKind::Match { arms, .. } => {
            assert_eq!(arms.len(), 15);
            assert!(matches!(&arms[0].pattern, Pattern::Int(5, _)));
            assert!(matches!(&arms[1].pattern, Pattern::Int(-5, _)));
            assert!(matches!(&arms[2].pattern, Pattern::Float(f, _) if *f == 2.5));
            assert!(matches!(&arms[3].pattern, Pattern::Float(f, _) if *f == -2.5));
            assert!(matches!(&arms[4].pattern, Pattern::Str(s, _) if s == "نص"));
            assert!(matches!(&arms[5].pattern, Pattern::Bool(true, _)));
            assert!(matches!(&arms[6].pattern, Pattern::Bool(false, _)));
            assert!(matches!(&arms[7].pattern, Pattern::Name(i) if i.name == "لا_شيء"));
            for (i, head, bind) in [(8, "نجاح", "س"), (9, "فشل", "سبب"), (10, "بعض", "ع"), (11, "دائرة", "د")] {
                match &arms[i].pattern {
                    Pattern::Ctor { path, args, .. } => {
                        assert_eq!(path.len(), 1);
                        assert_eq!(path[0].name, head);
                        assert!(matches!(&args[0], Pattern::Name(n) if n.name == bind));
                    }
                    other => panic!("{other:?}"),
                }
            }
            assert!(matches!(&arms[12].pattern, Pattern::Name(i) if i.name == "أحمر"));
            assert!(matches!(&arms[13].pattern, Pattern::Wildcard(_)));
            assert!(matches!(&arms[14].pattern, Pattern::Ctor { args, .. } if matches!(args[0], Pattern::Wildcard(_))));
        }
        k => panic!("{k:?}"),
    }
    assert_eq!(codes("حسب س\n    حالة \"{س}\"\n        اطبع 1\n"), vec!["P013"]);
}

#[test]
fn row_use() {
    match first_kind("استخدم ملفات") {
        StmtKind::Use { path } => assert_eq!(path[0].name, "ملفات"),
        k => panic!("{k:?}"),
    }
}

#[test]
fn row_expression_statement() {
    assert_eq!(ex("كافئ المتأخر مع 5"), "(call كافئ المتأخر مع=5)");
    assert_eq!(ex("أضف س إلى القائمة"), "(call أضف س إلى=القائمة)");
    assert_eq!(ex("رتّب القائمة"), "(call رتب القائمة)");
}

#[test]
fn comments_blank_lines_semicolons() {
    let src = "-- تعليق\n\nليكن س = 1  # كمان\n\n    -- تعليق مزاح\nاطبع س\n";
    assert_eq!(p(src).stmts.len(), 2);
    assert_eq!(p("ليكن س = 1؛ ليكن ص = 2؛ اطبع س + ص").stmts.len(), 3);
    assert!(p("").stmts.is_empty());
    assert_eq!(p("إذا س\r\n    اطبع 1\r\nاطبع 2\r\n").stmts.len(), 2);
}

#[test]
fn stmt_spans_cover_blocks() {
    let src = "إذا س\n    اطبع 1\nوإلا\n    اطبع 2\nاطبع 3\n";
    let prog = p(src);
    let sp = prog.stmts[0].span;
    assert_eq!(&src[sp.start as usize..sp.end as usize], "إذا س\n    اطبع 1\nوإلا\n    اطبع 2");
    let sp = prog.stmts[1].span;
    assert_eq!(&src[sp.start as usize..sp.end as usize], "اطبع 3");
}

// ---------------------------------------------------------------------------
// the five programs of the hybrid syntax
// ---------------------------------------------------------------------------

#[test]
fn program_p1_greeting() {
    let src = "\
ليكن اسم = اسأل \"ما اسمك؟\"
ليكن عمر = اسأل \"كم عمرك؟\"
اطبع \"أهلا يا\" و الاسم
إذا العمر لا يقل عن 18
    اطبع \"أنت بالغ\"
وإلا
    اطبع \"أنت صغير\"
";
    let prog = p(src);
    assert_eq!(prog.stmts.len(), 4);
    let StmtKind::If { branches, else_block } = &prog.stmts[3].kind else { panic!() };
    assert_eq!(sx(&branches[0].0), "(>= العمر 18)");
    assert!(else_block.is_some());
}

#[test]
fn program_p2_numbers() {
    let src = "\
ليكن الناتج = 0
لكل رقم من 1 إلى 10
    الناتج = الناتج + الرقم
اطبع \"المجموع:\" و الناتج

ليكن علامات = قائمة 70 و 85 و 92 و 60
اطبع \"المعدل:\" و متوسط العلامات
اطبع \"الأعلى:\" و أكبر العلامات
اطبع \"عدد من 80 فأكثر:\" و عدد العلامات التي لا تقل عن 80
";
    let prog = p(src);
    assert_eq!(prog.stmts.len(), 7);
    let StmtKind::Expr(e) = &prog.stmts[6].kind else { panic!() };
    assert_eq!(
        sx(e),
        "(call اطبع (str 'عدد من 80 فأكثر:') (call عدد (call %صفي العلامات (fn [%ع] (>= %ع 80)))))"
    );
}

#[test]
fn program_p3_functions() {
    let src = "\
عرّف مضروب ن
    إذا ن لا يزيد عن 1
        أرجع 1
    أرجع ن × مضروب (ن - 1)

اطبع مضروب 5

عرّف رحّب اسم مع تحية = \"أهلا\"
    اطبع تحية و اسم

رحّب \"سامي\"
رحّب \"سامي\" مع \"مرحبا\"

ليكن أرقام = قائمة 1 و 2 و 3 و 4
ليكن ضعف = رقم يعطي الرقم × 2
اطبع طبّق ضعف على 5
اطبع طبّق ضعف على الأرقام
";
    let prog = p(src);
    assert_eq!(prog.stmts.len(), 9);
    let StmtKind::Expr(e) = &prog.stmts[4].kind else { panic!() };
    assert_eq!(sx(e), "(call رحب (str 'سامي') مع=(str 'مرحبا'))");
}

#[test]
fn program_p4_types() {
    let src = "\
نوع طالب له اسم و علامة
    عرّف ناجح
        أرجع علامة الطالب لا تقل عن 50
    عدّل كافئ مع نقاط
        علامة الطالب = علامة الطالب + النقاط

ليكن متأخر = طالب له اسم \"عمر\" و علامة 48
كافئ المتأخر مع 5

ليكن طلاب = قائمة
    طالب له اسم \"سامي\" و علامة 70
    طالب له اسم \"ليلى\" و علامة 45
    المتأخر

لكل طالب في الطلاب
    إذا ناجح الطالب
        اطبع اسم الطالب و علامة الطالب
";
    let prog = p(src);
    assert_eq!(prog.stmts.len(), 5);
    let StmtKind::Bind { value, .. } = &prog.stmts[3].kind else { panic!() };
    assert_eq!(
        sx(value),
        "(list (call طالب اسم=(str 'سامي') علامة=70) (call طالب اسم=(str 'ليلى') علامة=45) المتأخر)"
    );
    let StmtKind::For { body, .. } = &prog.stmts[4].kind else { panic!() };
    let StmtKind::If { branches, .. } = &body[0].kind else { panic!() };
    assert_eq!(sx(&branches[0].0), "(call ناجح الطالب)");
}

#[test]
fn program_p5_results_match_dicts() {
    let src = "\
نوع شكل إما دائرة لها نق أو مستطيل له عرض و طول أو نقطة

عرّف مساحة ش
    حسب ش
        حالة دائرة
            أرجع 3.14 × نق ش × نق ش
        حالة مستطيل
            أرجع عرض ش × طول ش
        وإلا
            أرجع 0

ليكن ن = صحيح اسأل \"رقم؟\" عند الفشل 0
ليكن نتيجة = اقرأ \"ملف.txt\"
حسب نتيجة
    حالة نجاح نص
        اطبع نص
    حالة فشل سبب
        اطبع \"فشل:\" و سبب

ليكن ق = قاموس \"أ\" هو 1 و \"ب\" هو 2
اطبع قيمة \"أ\" من ق
ضع 3 في ق عند \"ج\"
ليكن م = حاول اقرأ \"ملف.txt\"
اطبع مساحة (دائرة لها نق 2)
";
    let prog = p(src);
    assert_eq!(prog.stmts.len(), 10);
    let StmtKind::Bind { value, .. } = &prog.stmts[2].kind else { panic!() };
    assert_eq!(sx(value), "(call %عند_الفشل (call صحيح (call اسأل (str 'رقم؟'))) 0)");
}

// ---------------------------------------------------------------------------
// teaching errors
// ---------------------------------------------------------------------------

#[test]
fn colon_after_header_is_friendly() {
    // a `:` that ends the header line is accepted (warning R007 in `lint.rs`, removed by the formatter)
    for src in [
        "إذا س أكبر من 3:\n    اطبع 1\n",
        "طالما س أصغر من 3:\n    اطبع 1\n",
        "لكل س في ق:\n    اطبع 1\n",
        "عرّف ف ن:\n    اطبع 1\n",
        "حسب س:\n    حالة 1\n        اطبع 1\n",
        "إذا س\n    اطبع 1\nوإلا:\n    اطبع 2\n",
        "كرر 3 مرات:\n    اطبع 1\n",
        "نوع ب إما أ أو ج\n",
    ] {
        parse(src, FileId(0)).unwrap_or_else(|d| panic!("{src}: {:?}", d.iter().map(|d| &d.message).collect::<Vec<_>>()));
    }
    // a colon anywhere else keeps the teaching error
    for (src, fixed) in [
        ("إذا س أكبر من 3: اطبع 1\n", "إذا س أكبر من 3"),
        ("طالما س أصغر من 3: اطبع 1\n", "طالما س أصغر من 3"),
    ] {
        let ds = errs(src);
        assert_eq!(ds[0].code, "P002", "{src}");
        let _ = fixed;
        assert!(ds[0].help.is_some());
    }
    // the body is still checked
    assert_eq!(codes("إذا س:\n    ليكن = 1\n"), vec!["P001"]);
}

#[test]
fn empty_collections_alone() {
    // `قائمة` and `قاموس` with nothing after them are the empty ones (the vertical form stays)
    assert_eq!(bound("ليكن ن = قائمة"), "(list)");
    assert_eq!(bound("ليكن ن = قائمة\n"), "(list)");
    assert_eq!(bound("ليكن ن = قاموس"), "(dict)");
    assert_eq!(ex("قل (قائمة)"), "(call اطبع (list))");
    assert_eq!(ex("أضف قائمة إلى ق"), "(call أضف (list) إلى=ق)");
    assert_eq!(ex("قائمة قائمة و قائمة 1"), "(list (list) (list 1))");
    assert_eq!(ex("قائمة قائمة، قائمة"), "(list (list) (list))");
    assert_eq!(ex("قاموس \"أ\" هو قائمة و \"ب\" هو قاموس"), "(dict (str 'أ'):(list) (str 'ب'):(dict))");
    assert_eq!(ex("قائمة\n    1 و 2\n"), "(list 1 2)");
    assert_eq!(ex("قائمة فارغة"), "(list)");
    assert_eq!(bound("ليكن ن = قائمة"), bound("ليكن ن = قائمة فارغة"));
}

#[test]
fn relative_with_function_value() {
    assert_eq!(ex("ب التي (ن يعطي ن > 5)"), "(call %صفي ب (fn [%ع] (call (fn [ن] (> ن 5)) %ع)))");
    assert_eq!(ex("ب التي (فوق)"), "(call %صفي ب (fn [%ع] (call فوق %ع)))");
    // a value that is no function between the brackets is refused with the way to write it
    let ds = errs("ب التي (ن > 5)");
    assert_eq!(ds[0].code, "P001");
    assert!(ds[0].help.as_deref().unwrap_or("").contains("يعطي"));
}

#[test]
fn scientific_literals() {
    assert_eq!(ex("1.0e20"), "1e20");
    assert_eq!(ex("2.5e-3"), "0.0025");
    assert_eq!(ex("1e6"), "1000000.0");
    assert_eq!(ex("1.5E+2"), "150.0");
    assert_eq!(ex("3e0 + 1"), "(+ 3.0 1)");
    // not an exponent: a number followed by letters is still the error it was
    assert_eq!(codes("ليكن س = 1e"), vec!["L004"]);
    assert_eq!(codes("ليكن س = 2em"), vec!["L004"]);
    assert_eq!(codes("ليكن س = 1e999"), vec!["L005"]);
}

#[test]
fn text_inside_interpolation() {
    assert_eq!(ex("\"أول: {\"ا\" + \"ب\"}\""), "(str 'أول: ' ${(+ (str 'ا') (str 'ب'))})");
    assert_eq!(ex("\"{ا + \"\"}\""), "(str ${(+ ا (str ''))})");
    assert_eq!(ex("\"داخل {\"x{ا}y\"} نهاية\""), "(str 'داخل ' ${(str 'x' ${ا} 'y')} ' نهاية')");
    assert_eq!(ex("\"{قيمة \"أ\" من د}\""), "(str ${(call قيمة (str 'أ') من=د)})");
    // an unclosed brace is still L009, an unclosed inner text too
    assert_eq!(codes("قل \"{ا\""), vec!["L009"]);
    assert_eq!(codes("قل \"{\"ب}\""), vec!["L009"]);
}

#[test]
fn lone_variant_after_and() {
    let t = "نوع شكل إما دائرة لها نق أو نقطة أو مربع لها ض\n";
    assert_eq!(
        bound_last(&format!("{t}ليكن ش = قائمة دائرة لها نق 1 و نقطة")),
        "(list (call دائرة نق=1) نقطة)"
    );
    assert_eq!(
        bound_last(&format!("{t}ليكن ش = قائمة دائرة لها نق 1 و نقطة و مربع لها ض 2 و نقطة")),
        "(list (call دائرة نق=1) نقطة (call مربع ض=2) نقطة)"
    );
    // a name that is no variant is still the next field, which needs its value
    assert_eq!(codes(&format!("{t}ليكن ش = قائمة دائرة لها نق 1 و ضلع")), vec!["P001"]);
    // a variant followed by a value is a field of the constructor
    assert_eq!(
        bound_last("نوع ط إما دائرة أو نقطة\nليكن ش = ط له نقطة 3"),
        "(call ط نقطة=3)"
    );
    // the vertical declaration
    assert_eq!(
        bound_last("نوع شكل إما\n    دائرة لها نق\n    نقطة\nليكن ش = قائمة دائرة لها نق 1 و نقطة"),
        "(list (call دائرة نق=1) نقطة)"
    );
}

#[test]
fn call_with_brackets_everywhere() {
    let f = "عرّف مربع س\n    أرجع س * س\nعرّف جمع أ مع ب\n    أرجع أ + ب\n";
    for (src, want) in [
        ("قل مربع(4) + 1", "(call اطبع (+ (call مربع 4) 1))"),
        ("قل 1 + مربع(4)", "(call اطبع (+ 1 (call مربع 4)))"),
        ("قل 5 < مربع(3)", "(call اطبع (< 5 (call مربع 3)))"),
        ("قل مربع(3) أكبر من 5", "(call اطبع (> (call مربع 3) 5))"),
        ("قل جمع(1، 2) * جمع(3، 4)", "(call اطبع (* (call جمع 1 مع=2) (call جمع 3 مع=4)))"),
        ("قل مربع(جمع(1، 2))", "(call اطبع (call مربع (call جمع 1 مع=2)))"),
        ("قل جمع(مربع(2)، 1) + 1", "(call اطبع (+ (call جمع (call مربع 2) مع=1) 1))"),
        ("قل قائمة مربع(2) و جمع(1، 2)", "(call اطبع (list (call مربع 2) (call جمع 1 مع=2)))"),
    ] {
        let prog = p(&format!("{f}{src}"));
        let StmtKind::Expr(e) = &prog.stmts[2].kind else { panic!("{src}") };
        assert_eq!(sx(e), want, "{src}");
    }
    // in a return and a condition
    p(&format!("{f}عرّف ب س\n    أرجع مربع(س) + جمع(س، 1)\nإذا ليس مربع(2) == 5\n    قل 1\n"));
    // the commas fill the slots of a function that has no «مع»: one slot, or the header's order
    let g = "عرّف فرق أ من ب\n    أرجع ب - أ\nعرّف ثلاثي أ من ب إلى ج\n    أرجع أ\n";
    for (src, want) in [
        ("قل فرق(3، 10) + 1", "(call اطبع (+ (call فرق 3 من=10) 1))"),
        ("قل ثلاثي(1، 2، 3)", "(call اطبع (call ثلاثي 1 من=2 إلى=3))"),
        ("قل عنصر(1، ق)", "(call اطبع (call عنصر 1 من=ق))"),
        ("قل تقريب(2.5، 1) * 2", "(call اطبع (* (call تقريب 2.5 إلى=1) 2))"),
    ] {
        let prog = p(&format!("{g}{src}"));
        let StmtKind::Expr(e) = &prog.stmts[2].kind else { panic!("{src}") };
        assert_eq!(sx(e), want, "{src}");
    }
    // a comma after the group is the caller's, not one more argument
    assert_eq!(ex("قل ف(ق)، 3"), "(call اطبع (call ف ق) 3)");
    // a built-in with several slots has no order the parser knows: refused, with the way to write it
    let ds = errs("ضع(1، ق، 2)");
    assert_eq!(ds[0].code, "P001");
    assert!(ds[0].help.as_deref().unwrap_or("").contains("في"));
    // a preposition inside the brackets: refused with the line that is meant
    let ds = errs("عرّف جمع أ مع ب\n    أرجع أ + ب\nقل جمع(1 مع 2) + 5\n");
    assert_eq!(ds[0].code, "P001");
    assert_eq!(ds[0].suggestion.as_deref(), Some("قل جمع 1 مع 2 + 5"));
}

#[test]
fn missing_equals_in_let() {
    for src in ["ليكن عمر\n", "ليكن عمر 18\n", "ثابت ط\n"] {
        let ds = errs(src);
        assert_eq!(ds[0].code, "P001", "{src}");
        assert!(ds[0].message.contains('='), "{}", ds[0].message);
        assert!(ds[0].suggestion.is_some());
    }
    assert_eq!(codes("ليكن عمر == 18"), vec!["P003"]);
}

#[test]
fn assign_in_condition() {
    // a single `=` in the condition of إذا / وإلا إذا / طالما is equality (the old P003 there is gone)
    p("إذا س = 5\n    اطبع 1\n");
    p("طالما س = 5\n    توقف\n");
    // every other header that ends with `=` keeps the teaching error
    let ds = errs("لكل س في ق = 5\n    اطبع 1\n");
    assert_eq!(ds.len(), 1);
    assert_eq!(ds[0].code, "P003");
    assert_eq!(codes("كرر 3 مرات =\n    اطبع 1\n"), vec!["P003"]);
}

#[test]
fn glued_waw() {
    let ds = errs("اطبع \"أهلا\" والاسم\n");
    assert_eq!(ds.len(), 1);
    assert_eq!(ds[0].code, "P022");
    assert_eq!(ds[0].suggestion.as_deref(), Some("اطبع \"أهلا\" و الاسم"));
    assert_eq!(codes("قائمة 1 و 2 والثالث"), vec!["P022"]);
}

#[test]
fn article_head_error() {
    let ds = errs("الاسم \"س\"\n");
    assert_eq!(ds[0].code, "P023");
    assert!(ds[0].help.is_some());
}

#[test]
fn old_symbols_are_taught() {
    assert_eq!(codes("ليكن س = 1، 2"), vec!["P021"]);
    assert_eq!(codes("ليكن ق = {}"), vec!["P021"]);
    assert_eq!(codes("اطبع ق.طول"), vec!["P021"]);
    assert_eq!(codes("ليكن س = اقرأ \"ملف\"؟"), vec!["P021"]);
    assert_eq!(codes("دالة ف\n    اطبع 1\n"), vec!["P024"]);
    assert_eq!(codes("متغير س = 5\n"), vec!["P024"]);
    assert_eq!(codes("طابق س\n    حالة 1\n        اطبع 1\n"), vec!["P024"]);
}

#[test]
fn unclosed_paren() {
    let src = "اطبع (1 + 2\nليكن س = 5\n";
    let ds = errs(src);
    assert_eq!(ds[0].code, "P004");
    assert_eq!(&src[ds[0].span.start as usize..ds[0].span.end as usize], "(");
    assert!(ds[0].help.is_some());
    assert_eq!(codes("ليكن س = (1 + 2"), vec!["P004"]);
    assert_eq!(codes("ليكن س = ("), vec!["P004"]);
    assert_eq!(codes("اطبع (1\nاطبع (2)\n"), vec!["P004"]);
}

#[test]
fn unexpected_indent() {
    let ds = errs("اطبع 1\n    اطبع 2\nاطبع 3\n");
    assert_eq!(ds.len(), 1);
    assert_eq!(ds[0].code, "P005");
    assert_eq!(codes("اطبع 1\n    اطبع 2\nلكل س في ق = 3\n    اطبع 1\n"), vec!["P005", "P003"]);
    assert_eq!(codes("    اطبع 1\n"), vec!["P005"]);
}

#[test]
fn expected_indented_block() {
    assert_eq!(codes("إذا س\nاطبع 1\n"), vec!["P006"]);
    assert_eq!(codes("عرّف ف\n"), vec!["P006"]);
    assert_eq!(codes("عرّف ف"), vec!["P006"]);
    assert_eq!(codes("حسب س\nاطبع 1\n"), vec!["P006"]);
    assert_eq!(codes("إذا س\nليكن = 5\n"), vec!["P006", "P001"]);
    assert_eq!(codes("إذا س\n    إذا ص\n    اطبع 1\n"), vec!["P006"]);
}

#[test]
fn else_without_if() {
    assert_eq!(codes("وإلا\n    اطبع 1\n"), vec!["P007"]);
    assert_eq!(codes("اطبع 1\nوإلا إذا س\n    اطبع 1\n"), vec!["P007"]);
    assert_eq!(codes("إذا س\n    اطبع 1\nاطبع 2\nوإلا\n    اطبع 3\n"), vec!["P007"]);
}

#[test]
fn reserved_words() {
    assert_eq!(codes("ليكن إذا = 5"), vec!["P014"]);
    assert_eq!(codes("عرّف طالما\n    اطبع 1\n"), vec!["P014"]);
    assert_eq!(codes("ليكن ط = انتظر 5"), vec!["P015"]);
    assert_eq!(codes("ليكن س = غير_آمن"), vec!["P015"]);
}

#[test]
fn unexpected_token_names_it() {
    let ds = errs("ليكن س = \n");
    assert_eq!(ds[0].code, "P001");
    assert!(ds[0].message.contains("نهاية السطر"), "{}", ds[0].message);
    let ds = errs("ليكن س = إذا\n");
    assert!(ds[0].message.contains("كلمة «إذا»"), "{}", ds[0].message);
    let ds = errs("اطبع 1 2\n");
    assert_eq!(ds[0].code, "P001");
    assert!(ds[0].message.contains("رقم") || ds[0].message.contains("نهاية"));
    let ds = errs("ليكن\n");
    assert!(ds[0].message.contains("نهاية السطر"));
}

#[test]
fn multiple_errors_in_one_run() {
    let src = "ليكن = 1\nلكل س في ق = 2\n    اطبع 1\nاطبع (\n";
    assert_eq!(codes(src), vec!["P001", "P003", "P004"]);
    let src = "عرّف ف\n    ليكن = 1\n    ليكن س = 2\n    أرجع س س\n\nعرّف ج\n    لكل س في ق = 3\n        اطبع 1\n";
    let c = codes(src);
    assert!(c.contains(&"P001") && c.contains(&"P003"), "{c:?}");
}

#[test]
fn errors_have_arabic_help() {
    let srcs = [
        "إذا س:\n    اطبع 1\n",
        "لكل س في ق = 3\n    اطبع 1\n",
        "اطبع (\n",
        "إذا س\nاطبع 1\n",
        "وإلا\n    اطبع 1\n",
        "ليكن س\n",
        "اطبع 1، 2\n",
        "الاسم \"س\"\n",
        "اطبع \"أ\" والاسم\n",
        "أ أصغر من ب أصغر من ج\n",
    ];
    for s in srcs {
        for d in parse(s, FileId(0)).err().unwrap_or_default() {
            assert!(d.help.is_some(), "no help for {s:?}: {}", d.message);
            assert!(d.message.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)), "{}", d.message);
            assert!(d.code.starts_with('P'));
        }
    }
}

#[test]
fn lexer_errors_pass_through() {
    assert_eq!(codes("ليكن ٣س = 1"), vec!["L004"]);
}

#[test]
fn parse_tokens_without_source_works() {
    let toks = lexer::lex("إذا س: اطبع 1\n", FileId(0)).unwrap();
    let ds = parse_tokens(toks, FileId(0)).unwrap_err();
    assert_eq!(ds[0].code, "P002");
    let mut toks = lexer::lex("ليكن س = 1\n", FileId(0)).unwrap();
    toks.pop();
    assert!(parse_tokens(toks, FileId(0)).is_ok());
    assert!(parse_tokens(vec![], FileId(0)).unwrap().stmts.is_empty());
}

// ---------------------------------------------------------------------------
// robustness
// ---------------------------------------------------------------------------

#[test]
fn deep_parens() {
    let n = 5000;
    let src = format!("ليكن س = {}1{}", "(".repeat(n), ")".repeat(n));
    assert_eq!(codes(&src), vec!["P018"]);
    let src = format!("ليكن س = {}1{}", "(".repeat(30), ")".repeat(30));
    assert!(parse(&src, FileId(0)).is_ok());
}

#[test]
fn deep_chains() {
    let src = format!("ليكن س = {}1", "ليس ".repeat(5000));
    assert!(parse(&src, FileId(0)).is_err());
    let src = format!("ليكن س = 1{}", " + 1".repeat(5000));
    assert!(parse(&src, FileId(0)).is_err());
    let src = format!("ليكن س = {}2", "2^".repeat(5000));
    assert!(parse(&src, FileId(0)).is_err());
    let src = format!("ليكن س = {}ص", "ف ".repeat(5000));
    assert!(parse(&src, FileId(0)).is_err());
    let src = format!("ليكن س = {}1", "قائمة ".repeat(5000));
    assert!(parse(&src, FileId(0)).is_err());
    let src = format!("ليكن س = {}1", "نجاح ".repeat(5000));
    assert!(parse(&src, FileId(0)).is_err());
}

#[test]
fn deep_blocks_on_small_stack() {
    // Must work on a small stack (the CLI may run on a 1 MB main thread).
    let h = std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(|| {
            for n in [10usize, 60, 63, 64, 65, 200, 3000] {
                let mut src = String::new();
                for i in 0..n {
                    src.push_str(&"    ".repeat(i));
                    src.push_str("إذا س\n");
                }
                src.push_str(&"    ".repeat(n));
                src.push_str("اطبع 1\n");
                let _ = parse(&src, FileId(0));
                let _ = parse(&format!("ليكن س = {}1{}", "(".repeat(n), ")".repeat(n)), FileId(0));
                let _ = parse(&format!("ليكن س = {}ص", "ف ".repeat(n)), FileId(0));
                let _ = parse(&format!("ليكن س = {}1", "قائمة ".repeat(n)), FileId(0));
                let _ = parse(&format!("ليكن س = {}1", "نجاح ".repeat(n)), FileId(0));
                let _ = parse(&format!("ليكن س = {}1", "س يعطي ".repeat(n)), FileId(0));
                let _ = parse(&format!("ليكن س = {}ص", "ط له ع ".repeat(n)), FileId(0));
                let _ = parse(&format!("ليكن س = ص{}", " التي أكبر من 1".repeat(n)), FileId(0));
            }
        })
        .unwrap();
    h.join().unwrap();
}

#[test]
fn garbage_never_panics() {
    let pieces = [
        "إذا", "وإلا", "طالما", "كرر", "مرات", "لكل", "في", "من", "إلى", "مع", "على", "عند", "عن", "عرّف", "عدّل",
        "أرجع", "نوع", "له", "إما", "أو", "حسب", "حالة", "استخدم", "ليكن", "ثابت", "ليس", "و", "صح", "اطبع", "حاول",
        "نجاح", "فشل", "قائمة", "قاموس", "فارغة", "هو", "يعطي", "ضمن", "التي", "لا", "يقل", "يساوي", "شيء",
        "الفشل", "أكبر", ":", "(", ")", "[", "]", "{", "}", ",", "،", ".", "؟", "=", "==", "+=", "-", "^", "//",
        "<", ">=", "س", "ص", "الاسم", "٣", "٣٫٥", "\"نص {س}\"", "\"{}\"", "\n", "\n    ", "\n        ", "\n", "؛", " ",
    ];
    let mut state: u64 = 0x2545F4914F6CDD1D;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..6000 {
        let len = (next() % 16) as usize + 1;
        let mut src = String::new();
        for _ in 0..len {
            src.push_str(pieces[(next() % pieces.len() as u64) as usize]);
            src.push(' ');
        }
        let _ = parse(&src, FileId(0));
    }
}

#[test]
fn wait_statement_and_every_moment_desugar() {
    assert_eq!(ex("انتظر 500"), "(call انتظر 500)");
    let prog = p("انتظر 500
كل لحظة
    اطبع 1
");
    assert_eq!(prog.stmts.len(), 2);
    match &prog.stmts[0].kind {
        StmtKind::Expr(e) => assert!(sx(e).starts_with("(call انتظر"), "{}", sx(e)),
        o => panic!("{o:?}"),
    }
    match &prog.stmts[1].kind {
        StmtKind::For { var, iter, body, .. } => {
            assert_eq!(var.name, "%لحظة");
            assert_eq!(sx_call_name(iter), "%كل_لحظة");
            assert_eq!(body.len(), 1);
        }
        o => panic!("{o:?}"),
    }
    // `كل` stays an ordinary name elsewhere
    assert!(parse("ليكن كل = 3
اطبع كل
", FileId(0)).is_ok());
}

fn sx_call_name(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Call { callee, .. } => match &callee.kind {
            ExprKind::Name(n) => n.name.clone(),
            _ => String::new(),
        },
        _ => String::new(),
    }
}

// ----- variants (قرارات-البحث-والإكمال ٣) -------------------------------------------

/// The AST of `src` without positions.
fn shape(src: &str) -> String {
    let dbg = format!("{:?}", p(src));
    let mut out = String::new();
    let mut rest = dbg.as_str();
    while let Some(i) = rest.find("Span {") {
        out.push_str(&rest[..i]);
        rest = &rest[i + rest[i..].find('}').unwrap() + 1..];
    }
    out + rest
}

fn same(canonical: &str, variants: &[&str]) {
    let want = shape(canonical);
    for v in variants {
        assert_eq!(shape(v), want, "`{v}` should parse like `{canonical}`");
    }
}

#[test]
fn comparison_variants_ge() {
    same(
        "ليكن ب = س لا يقل عن 3",
        &[
            "ليكن ب = س لا تقل عن 3",
            "ليكن ب = س أكبر من أو يساوي 3",
            "ليكن ب = س اكبر من أو يساوي 3",
            "ليكن ب = س أكبر من أو تساوي 3",
            "ليكن ب = س أكثر من أو يساوي 3",
            "ليكن ب = س ليس أقل من 3",
            "ليكن ب = س ليس اقل من 3",
            "ليكن ب = س ليس أصغر من 3",
            "ليكن ب = س >= 3",
        ],
    );
    assert_eq!(ex("س لا تقل عن 3"), "(>= س 3)");
    assert_eq!(ex("س أكبر من أو تساوي 3"), "(>= س 3)");
    assert_eq!(ex("س ليس أقل من 3"), "(>= س 3)");
}

#[test]
fn comparison_variants_le() {
    same(
        "ليكن ب = س لا يزيد عن 3",
        &[
            "ليكن ب = س لا تزيد عن 3",
            "ليكن ب = س أصغر من أو يساوي 3",
            "ليكن ب = س أصغر من أو تساوي 3",
            "ليكن ب = س أقل من أو يساوي 3",
            "ليكن ب = س ليس أكثر من 3",
            "ليكن ب = س ليس أكبر من 3",
            "ليكن ب = س <= 3",
        ],
    );
    assert_eq!(ex("س ليس أكثر من 3"), "(<= س 3)");
}

#[test]
fn comparison_variants_gt_lt_eq_ne() {
    same("ليكن ب = س أكبر من 3", &["ليكن ب = س اكبر من 3", "ليكن ب = س أكثر من 3", "ليكن ب = س اكثر من 3", "ليكن ب = س > 3"]);
    same("ليكن ب = س أصغر من 3", &["ليكن ب = س اصغر من 3", "ليكن ب = س أقل من 3", "ليكن ب = س اقل من 3", "ليكن ب = س < 3"]);
    same("ليكن ب = س يساوي 3", &["ليكن ب = س تساوي 3", "ليكن ب = س == 3"]);
    same("ليكن ب = س لا يساوي 3", &["ليكن ب = س لا تساوي 3", "ليكن ب = س != 3"]);
    assert_eq!(ex("س أكثر من 3"), "(> س 3)");
    assert_eq!(ex("س أقل من 3"), "(< س 3)");
    // relative clauses use the same phrases
    assert_eq!(ex("الأرقام التي أقل من 3"), "(call %صفي الأرقام (fn [%ع] (< %ع 3)))");
    assert_eq!(ex("الأرقام التي ليس أقل من 3"), "(call %صفي الأرقام (fn [%ع] (>= %ع 3)))");
    assert_eq!(ex("الأرقام التي أكبر من أو تساوي 3"), "(call %صفي الأرقام (fn [%ع] (>= %ع 3)))");
}

#[test]
fn comparison_words_as_plain_names_still_work() {
    // `أكبر` is also the max builtin; without `من` after it, nothing changes
    assert_eq!(ex("أكبر 3"), "(call أكبر 3)");
    assert_eq!(ex("ن أكثر من أقل"), "(> ن أقل)");
}

#[test]
fn chained_variant_comparison_is_still_an_error() {
    assert_eq!(codes("س أكثر من ص أقل من ج"), vec!["P010"]);
}

#[test]
fn keyword_aliases_parse_alike() {
    same("ليكن س = 1", &["لتكن س = 1", "وليكن س = 1", "فليكن س = 1", "ولتكن س = 1", "فلتكن س = 1"]);
    same("اطبع 1", &["اطبع 1"]);
    same("عرّف ف\n    إذا صح\n        أرجع 1\n", &["عرّف ف\n    اذا صح\n        ارجع 1\n"]);
    same("استخدم رياضيات", &["استعمل رياضيات"]);
    same(
        "حسب س\n    حالة 1\n        اطبع 1\n",
        &["حسب س\n    حاله 1\n        اطبع 1\n"],
    );
    same("الأرقام التي أكبر من 3", &["الأرقام اللتي أكبر من 3"]);
    same(
        "إذا س\n    اطبع 1\nوإلا\n    اطبع 2\n",
        &["إذا س\n    اطبع 1\nوالا\n    اطبع 2\n"],
    );
}

#[test]
fn let_with_waw_fa_only_at_line_start() {
    // mid-line they are just names
    assert_eq!(ex("اطبع وليكن"), "(call اطبع وليكن)");
}

#[test]
fn never_auto_strip_waw_fa() {
    p("ليكن فارغة = 1\nليكن وعد = 2\nليكن ولد = 3\nاطبع فارغة و وعد و ولد");
    p("ليكن فرق = 1\nاطبع فرق");
    assert_eq!(ex("فشل \"x\""), "(call فشل (str 'x'))");
    p("لكل س في قائمة 1 و 2\n    اطبع س\n");
}

#[test]
fn fa_al_jawab() {
    // `إذا COND فأرجع x`  ==  the same `If` with a one-statement block
    same("عرّف ف س\n    إذا س يساوي 0\n        أرجع صح\n", &["عرّف ف س\n    إذا س يساوي 0 فأرجع صح\n"]);
    same("حلقة_صغيرة", &["حلقة_صغيرة"]);
    same(
        "كرر 3 مرات\n    إذا س أكبر من 10\n        توقف\n",
        &["كرر 3 مرات\n    إذا س أكبر من 10 فتوقف\n"],
    );
    same(
        "كرر 3 مرات\n    إذا س أكبر من 10\n        تابع\n",
        &["كرر 3 مرات\n    إذا س أكبر من 10 فتابع\n"],
    );
    same("إذا خطأ\n    اطبع \"لا\"\n", &["إذا خطأ فاطبع \"لا\"\n", "اذا خطأ فاطبع \"لا\"\n"]);
    same("عرّف ف\n    إذا صح\n        أرجع\n", &["عرّف ف\n    إذا صح فأرجع\n", "عرّف ف\n    إذا صح فارجع\n"]);
    // with a following branch, and as `وإلا إذا`
    same(
        "عرّف ف س\n    إذا س أصغر من 0\n        أرجع 1\n    وإلا إذا س يساوي 0\n        أرجع 2\n    وإلا\n        أرجع 3\n",
        &["عرّف ف س\n    إذا س أصغر من 0 فأرجع 1\n    وإلا إذا س يساوي 0 فأرجع 2\n    وإلا\n        أرجع 3\n"],
    );
    // the condition may end in a name: the فاء word is not swallowed as an argument
    same("عرّف ف س مع ص\n    إذا س يساوي ص\n        أرجع صح\n", &["عرّف ف س مع ص\n    إذا س يساوي ص فأرجع صح\n"]);
    same("إذا ن لا يقل عن 5\n    اطبع ن و 1\n", &["إذا ن لا يقل عن 5 فاطبع ن و 1\n"]);
}

#[test]
fn fa_al_jawab_misuse() {
    assert_eq!(codes("فأرجع 1"), vec!["P026"]);
    assert_eq!(codes("فتوقف"), vec!["P026"]);
    assert_eq!(codes("اطبع 1 فاطبع 2"), vec!["P001"]);
}

#[test]
fn rejections_have_friendly_errors() {
    let d = errs("وإذا س\n    اطبع 1\n");
    assert_eq!(d[0].code, "P027");
    assert!(d[0].message.contains("إذا أم وإلا إذا؟"));
    assert_eq!(codes("فإذا س\n    اطبع 1\n"), vec!["P027"]);
    let d = errs("إذا س\n    اطبع 1\nإلا\n    اطبع 2\n");
    assert!(d.iter().any(|x| x.code == "P028"));
}

#[test]
fn one_line_if_and_while() {
    for (block, line) in [
        ("كرر 3 مرات\n    إذا س = 5\n        توقف\n", "كرر 3 مرات\n    إذا س = 5 توقف\n"),
        ("إذا ع > 3\n    اطبع \"كبير\"\nوإلا\n    اطبع \"صغير\"\n", "إذا ع > 3 اطبع \"كبير\" وإلا اطبع \"صغير\"\n"),
        ("إذا ع > 3\n    ص = 1\nوإلا إذا ع > 1\n    ص += 2\nوإلا\n    احسب 3\n", "إذا ع > 3 ص = 1\nوإلا إذا ع > 1 ص += 2\nوإلا احسب 3\n"),
        ("طالما ع < 3\n    ع += 1\n", "طالما ع < 3 ع += 1\n"),
        ("طالما صح\n    إذا ا = 5\n        زد ا\n    وإلا\n        انقص ا\n", "طالما صح\n    إذا ا = 5 زد ا وإلا أنقص ا\n"),
        ("عرّف ف س\n    إذا س\n        أرجع\n    وإلا\n        أرجع 2\n", "عرّف ف س\n    إذا س أرجع وإلا أرجع 2\n"),
    ] {
        same(block, &[line]);
    }
}

#[test]
fn one_line_body_is_one_simple_statement() {
    for src in ["إذا ع أكبر من 3 4\n", "إذا ع طالما ص\n    اطبع 1\n", "إذا ع ليكن س = 1\n", "إذا ع = 1 اطبع 1 اطبع 2\n"] {
        assert_eq!(codes(src)[0], "P001", "{src}");
    }
}

#[test]
fn return_outside_a_function_is_found_before_running() {
    let d = errs("طالما صح\n    إذا صح أرجع\n");
    assert_eq!((d.len(), d[0].code), (1, "X019"));
    assert_eq!(d[0].suggestion.as_deref(), Some("توقف"));
    let d = errs("أرجع 1\n");
    assert_eq!((d[0].code, d[0].suggestion.as_deref()), ("X019", None));
    // a loop around a definition is not a loop around its body
    p("كرر 2 مرات\n    عرّف ف\n        أرجع 1\n");
}

#[test]
fn step_words_without_a_number() {
    same("س = س + 1\n", &["زد س\n", "زِد س\n", "زد س 1\n", "زد س بـ 1\n"]);
    same("س = س - 1\n", &["انقص س\n", "أنقص س\n", "انقص س بـ 1\n"]);
    same("س = س + 5\n", &["زد س بـ 5\n", "زد س 5\n"]);
    same("س = س + ب\n", &["زد س ب\n"]);
}
