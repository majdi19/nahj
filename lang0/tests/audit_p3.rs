//! Syntax audit, phase 3 (decision 11, ن10 and the ready-to-paste fixes): counting from 1 with no wrap-around, the loop that stops
//! one short, `العنصر`, and the messages that carry the corrected line. Every fix a message offers is applied to its probe and the
//! probe has to run (or at least pass the step that refused it) on both engines.

use lang0::diag::Diagnostic;
use lang0::span::SourceMap;
use lang0::Io;

fn run(src: &str, vm: bool) -> (String, Result<(), Vec<Diagnostic>>) {
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let (r, _) = lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, vm);
    (String::from_utf8_lossy(&out).replace("\r\n", "\n"), r)
}

/// The first error of the program on both engines (they must agree on the code and the message).
fn error(src: &str) -> Diagnostic {
    let (_, a) = run(src, false);
    let (_, b) = run(src, true);
    let (a, b) = (a.expect_err(src), b.expect_err(src));
    assert_eq!((a[0].code, &a[0].message, &a[0].help, &a[0].suggestion), (b[0].code, &b[0].message, &b[0].help, &b[0].suggestion), "{src}");
    a[0].clone()
}

fn prints(src: &str) -> String {
    let (a, ra) = run(src, false);
    let (b, rb) = run(src, true);
    assert!(ra.is_ok() && rb.is_ok(), "{src}: {:?} {:?}", ra.err().map(|d| d[0].message.clone()), rb.err().map(|d| d[0].message.clone()));
    assert_eq!(a, b, "{src}");
    a
}

/// `src` with the line of the error replaced by its suggestion (the indentation stays).
fn fixed(src: &str, d: &Diagnostic) -> String {
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    let (line, _) = sm.line_col(id, d.span.start);
    let fix = d.suggestion.clone().unwrap_or_else(|| panic!("no suggestion: {d:?}"));
    src.lines()
        .enumerate()
        .map(|(i, l)| if i + 1 == line { format!("{}{}", &l[..l.len() - l.trim_start().len()], fix) } else { l.to_string() })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// The error, then the program with its suggestion applied runs and prints `want`.
fn fix_runs(src: &str, code: &str, want: &str) -> Diagnostic {
    let d = error(src);
    assert_eq!(d.code, code, "{src}: {}", d.message);
    let better = fixed(src, &d);
    assert_eq!(prints(&better), want, "after the fix:\n{better}");
    d
}

#[test]
fn counting_from_one_without_wrap_around() {
    // written positions: refused before running, with the fix
    let d = fix_runs("ليكن س = [10، 20]\nاطبع س[0]\n", "P048", "10\n");
    assert!(d.help.unwrap().contains("العد بنهج من 1: الأول س[1]"));
    let d = fix_runs("ليكن س = [10، 20]\nاطبع س[-1]\n", "P048", "20\n");
    assert!(d.help.unwrap().contains("للآخر اكتب س[طول س]"));
    fix_runs("ليكن س = [10، 20، 30]\nاطبع س[-2] + 1\n", "P048", "21\n");
    fix_runs("ليكن س = [10، 20]\nس[0] = 5\nاطبع س\n", "P048", "[5، 20]\n");
    // a dictionary of the program keeps 0 and negatives as keys
    assert_eq!(prints("ليكن د = قاموس 0 هو \"صفر\" و -1 هو \"سالب\"\nاطبع د[0] و د[-1]\n"), "صفر سالب\n");
    // computed positions: an error while running, saying how to count, with the value shown
    for src in [
        "ليكن س = [1، 2]\nليكن ي = 0\nاطبع س[ي]\n",
        "ليكن س = [1، 2]\nليكن ي = 0\nاطبع عنصر ي من س\n",
        "ليكن س = \"اب\"\nليكن ي = 0\nاطبع س[ي]\n",
    ] {
        let d = error(src);
        assert_eq!(d.code, "X005", "{src}");
        assert!(d.message.contains("الموقع 0"), "{}", d.message);
        assert!(d.help.unwrap().contains("العد بنهج من 1"), "{src}");
    }
    for src in [
        "ليكن س = [1، 2]\nاطبع عنصر -1 من س\n",
        "ليكن س = [1، 2]\nليكن ي = 0 - 1\nاطبع س[ي]\n",
        "ليكن س = [1، 2]\nاطبع عنصر (-2) من \"اب\"\n",
        "ليكن س = [1، 2]\nضع 9 في س عند -1\n",
        "ليكن س = [1، 2]\nاحذف -1 من س\n",
    ] {
        let d = error(src);
        assert_eq!(d.code, "X005", "{src}");
        assert!(d.message.contains("الموقع -"), "{}", d.message);
        assert!(d.help.unwrap().contains("طول"), "{src}");
    }
    // the last one is `س[طول س]`
    assert_eq!(prints("ليكن س = [1، 2، 3]\nاطبع س[طول س] و عنصر (طول س) من س\nضع 9 في س عند (طول س)\nاحذف (طول س) من س\nاطبع س\n"), "3 3\n[1، 2]\n");
}

#[test]
fn a_range_that_stops_one_short_is_a_warning() {
    let warn = |src: &str| {
        let mut sm = SourceMap::new();
        let id = sm.add("p.nahj", src.to_string());
        lang0::warnings(&sm, id).into_iter().filter(|d| d.code == "R008").collect::<Vec<_>>()
    };
    for src in [
        "ليكن س = [1، 2، 3]\nلكل ي من 1 إلى طول س - 1\n    اطبع س[ي]\n",
        "ليكن س = [1، 2، 3]\nلكل ي من 1 إلى (طول س) - 1\n    اطبع عنصر ي من س\n",
        "ليكن س = [1، 2، 3]\nلكل ي من 0 إلى طول س - 1\n    اطبع العنصر ي من س\n",
    ] {
        let w = warn(src);
        assert_eq!(w.len(), 1, "{src}");
        let help = w[0].help.clone().unwrap();
        assert!(help.contains("شامل الطرفين") && help.contains("لكل ي من 1 إلى طول س") && help.contains("لكل عنصر في س"), "{help}");
        assert_eq!(w[0].suggestion.as_deref(), Some("لكل ي من 1 إلى طول س"));
    }
    // no warning: the whole range, `لكل عنصر في`, or a loop that does not read the positions
    for src in [
        "ليكن س = [1، 2، 3]\nلكل ي من 1 إلى طول س\n    اطبع س[ي]\n",
        "ليكن س = [1، 2، 3]\nلكل ع في س\n    اطبع ع\n",
        "ليكن س = [1، 2، 3]\nلكل ي من 1 إلى طول س - 1\n    اطبع ي\n",
        "ليكن س = [1، 2، 3]\nلكل ي من 2 إلى طول س - 1\n    اطبع س[ي]\n",
    ] {
        assert!(warn(src).is_empty(), "{src}");
    }
}

#[test]
fn the_article_form_of_item() {
    assert_eq!(prints("ليكن س = [5، 6، 7]\nاطبع العنصر 2 من س\nليكن ي = 3\nاطبع العنصر ي من س و (العنصر (ي - 1) من س)\n"), "6\n7 6\n");
    assert_eq!(prints("ليكن ن = \"سلام\"\nاطبع العنصر 1 من ن\n"), "س\n");
    // anywhere else `العنصر` is a name as it was
    assert_eq!(prints("لكل عنصر في [1، 2]\n    اطبع العنصر\n"), "1\n2\n");
}

#[test]
fn the_dot_message_has_the_line() {
    let types = "نوع طالب له اسم و عمر\nليكن س = طالب له اسم \"علي\" و عمر 20\n";
    let d = fix_runs(&format!("{types}اطبع س.اسم\n"), "P021", "علي\n");
    assert_eq!(d.suggestion.as_deref(), Some("اطبع اسم س"));
    assert!(d.help.unwrap().contains("اسم س"));
    fix_runs(&format!("{types}ليكن ن = س.عمر + 1\nاطبع ن\n"), "P021", "21\n");
    let d = error(&format!("{types}عرّف طريقة ط\n    أرجع اسم ط\nاطبع س.طريقة()\n"));
    assert_eq!(d.suggestion.as_deref(), Some("اطبع طريقة س"));
    fix_runs(&format!("{types}عرّف أضف_إلى ط مع ك\n    أرجع (عمر ط) + ك\nاطبع س.أضف_إلى(5)\n"), "P021", "25\n");
}

#[test]
fn a_value_put_in_an_undefined_name_shows_the_definition() {
    // exp/da3-assign: `ضع V في NAME` on a name nobody defined defines it (tests/da3_assign.rs)
    assert_eq!(prints("ضع 2 في ع\nاطبع ع\n"), "2\n");
    let d = fix_runs("ع += 1\nاطبع ع\n", "X001", "0\n");
    assert_eq!(d.suggestion.as_deref(), Some("ليكن ع = 0"));
    // reading an undefined name keeps its old message
    assert!(error("اطبع ع\n").help.unwrap().contains("عرّفه"));
}

#[test]
fn parameters_need_their_preposition() {
    // `عرّف قسمة س ص`
    let d = error("عرّف قسمة س ص\n    أرجع س / ص\nاطبع قسمة 6 مع 3\n");
    assert_eq!((d.code, d.suggestion.as_deref()), ("P001", Some("عرّف قسمة س مع ص")));
    let help = d.help.clone().unwrap();
    assert!(help.contains("عرّف قسمة س مع ص") && help.contains("قسمة س مع ص"), "{help}");
    assert_eq!(prints(&fixed("عرّف قسمة س ص\n    أرجع س / ص\nاطبع قسمة 6 مع 3\n", &d)), "2.0\n");
    // `و` between parameters
    let d = error("عرّف جمع_ أ و ب\n    أرجع أ + ب\nاطبع جمع_ 1 مع 2\n");
    assert_eq!(d.suggestion.as_deref(), Some("عرّف جمع_ أ مع ب"));
    assert!(d.help.clone().unwrap().contains("جمع_ أ مع ب"));
    assert_eq!(prints(&fixed("عرّف جمع_ أ و ب\n    أرجع أ + ب\nاطبع جمع_ 1 مع 2\n", &d)), "3\n");
    // a default without `مع`
    let src = "عرّف ف س لقب = \"x\"\n    أرجع لقب\nاطبع ف 1\n";
    let d = error(src);
    assert_eq!(d.suggestion.as_deref(), Some("عرّف ف س مع لقب = \"x\""));
    assert_eq!(prints(&fixed(src, &d)), "x\n");
    // the call: a space where the preposition belongs
    let def = "عرّف ف س مع ص\n    أرجع س + ص\n";
    let d = error(&format!("{def}اطبع ف 1 2\n"));
    assert_eq!((d.code, d.suggestion.as_deref()), ("P001", Some("اطبع ف 1 مع 2")));
    assert_eq!(prints(&fixed(&format!("{def}اطبع ف 1 2\n"), &d)), "3\n");
    // the call: `=` after the preposition
    let src = "عرّف ف س مع لقب = \"x\"\n    أرجع س + لقب\nاطبع ف \"أ\" مع لقب = \"y\"\n";
    let d = error(src);
    assert_eq!((d.code, d.suggestion.as_deref()), ("P001", Some("اطبع ف \"أ\" مع \"y\"")));
    assert_eq!(prints(&fixed(src, &d)), "أy\n");
}

#[test]
fn membership_and_loops_of_other_languages() {
    // `في` as membership
    let src = "ليكن ح = \"a\"\nإذا ح في \"aeiou\"\n    اطبع \"علة\"\n";
    let d = error(src);
    assert_eq!((d.code, d.suggestion.as_deref()), ("X009", Some("إذا ح ضمن \"aeiou\"")));
    assert!(d.help.clone().unwrap().contains("للعضوية اكتب: إذا ح ضمن \"aeiou\""));
    assert_eq!(prints(&fixed(src, &d)), "علة\n");
    // `ليس ضمن`, and in a clause of `التي`
    assert_eq!(prints("ليكن ق = [1، 2]\nليكن ع = 5\nإذا ع ليس ضمن ق\n    اطبع \"خارج\"\nإذا 1 ليس ضمن ق\n    اطبع \"لا\"\nاطبع (ليس ع ضمن ق)\n"), "خارج\nصح\n");
    assert_eq!(prints("ليكن ق = [1، 2، 3، 4]\nليكن ر = [2، 4]\nاطبع ق التي ليس ضمن ر\n"), "[1، 3]\n");
    // `range`
    let src = "لكل ي في مدى(3)\n    اطبع ي\n";
    let d = error(src);
    assert_eq!((d.code, d.suggestion.as_deref()), ("X001", Some("لكل ي من 1 إلى 3")));
    assert_eq!(prints(&fixed(src, &d)), "1\n2\n3\n");
    let src = "ليكن ن = 2\nلكل ك في range(ن)\n    اطبع ك\n";
    let d = error(src);
    assert_eq!(d.suggestion.as_deref(), Some("لكل ك من 1 إلى ن"));
    assert_eq!(prints(&fixed(src, &d)), "1\n2\n");
    // `بينما` is `طالما` at the start of a line (no error any more)
    assert_eq!(prints("ليكن ن = 2\nبينما ن > 0\n    اطبع ن\n    ن -= 1\n"), "2\n1\n");
}
