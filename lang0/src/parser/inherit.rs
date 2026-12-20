//! `نوع T مثل A و B`: copies the parents' fields and methods into `T` before anything else sees the program,
//! so no engine knows about inheritance. A method written in `T` replaces the parent's; a method without a body
//! (required) has to be written by whoever is `مثل` its type. Top-level types of one file only.

use crate::ast::*;
use crate::diag::Diagnostic;
use crate::span::Span;

pub(super) fn expand(stmts: &mut [Stmt]) -> Result<(), Vec<Diagnostic>> {
    if !stmts.iter().any(|s| matches!(&s.kind, StmtKind::Type(t) if !t.parents.is_empty())) {
        return Ok(());
    }
    for i in 0..stmts.len() {
        resolve(stmts, i, &mut Vec::new()).map_err(|d| vec![d])?;
    }
    Ok(())
}

fn bad(span: Span, msg: String, help: &str) -> Diagnostic {
    Diagnostic::error("P001", span, msg).with_help(help)
}

fn resolve(stmts: &mut [Stmt], i: usize, open: &mut Vec<usize>) -> Result<(), Diagnostic> {
    let StmtKind::Type(t) = &stmts[i].kind else { return Ok(()) };
    if t.parents.is_empty() {
        return Ok(());
    }
    let (name, parents) = (t.name.clone(), t.parents.clone());
    if open.contains(&i) || open.len() > 64 {
        return Err(bad(name.span, format!("النوع «{}» مكتوب على أنه يرث من نفسه.", name.name), concat!("احذف اسم النوع نفسه من الأسماء بعد «", wn!(ctx.like), "».")));
    }
    open.push(i);
    let (mut fields, mut methods): (Vec<Field>, Vec<Method>) = (Vec::new(), Vec::new());
    for p in &parents {
        let found = stmts.iter().position(|s| matches!(&s.kind, StmtKind::Type(t) if !t.of_enum && t.name.name == p.name));
        let Some(j) = found else {
            return Err(bad(p.span, format!("لم يُعثر على نوع باسم «{}» في هذا الملف.", p.name), "عرّف هذا النوع في الملف نفسه خارج أي كتلة، أو صحّح الاسم."));
        };
        resolve(stmts, j, open)?;
        let StmtKind::Type(parent) = &stmts[j].kind else { continue };
        for f in &parent.fields {
            if !fields.iter().any(|x| x.name.name == f.name.name) {
                fields.push(f.clone());
            }
        }
        for m in &parent.methods {
            match methods.iter().position(|x| x.def.name.name == m.def.name.name) {
                None => methods.push(m.clone()),
                // a body fills a requirement; two different bodies need the child to choose
                Some(k) if methods[k].def.body.is_empty() => methods[k] = m.clone(),
                Some(k) if m.def.body.is_empty() || methods[k].recv == m.recv => {}
                Some(k) => {
                    let own = matches!(&stmts[i].kind, StmtKind::Type(t) if t.methods.iter().any(|x| x.def.name.name == m.def.name.name));
                    if !own {
                        let n = &methods[k].def.name.name;
                        return Err(bad(p.span, format!("الدالة «{n}» موجودة في نوعين، فلا يعرف نهج أيهما تقصد."), "اكتب الدالة داخل نوعك أنت، فيستعمل نهج دالتك."));
                    }
                }
            }
        }
    }
    open.pop();
    let StmtKind::Type(t) = &mut stmts[i].kind else { return Ok(()) };
    for f in std::mem::take(&mut t.fields) {
        if fields.iter().any(|x| x.name.name == f.name.name) {
            return Err(bad(f.name.span, format!("الحقل «{}» موجود أصلًا في النوع الذي «{}» مثله.", f.name.name, name.name), "احذفه من هنا."));
        }
        fields.push(f);
    }
    for m in std::mem::take(&mut t.methods) {
        match methods.iter().position(|x| x.def.name.name == m.def.name.name) {
            Some(k) => methods[k] = m,
            None => methods.push(m),
        }
    }
    let own = format!("ال{}", name.name);
    if let Some(m) = methods.iter().find(|m| m.def.body.is_empty() && m.recv != own) {
        let n = &m.def.name.name;
        return Err(bad(name.span, format!("يجب أن يعرّف النوع «{}» الدالة «{n}».", name.name), "النوع الذي يماثله يتطلبها. اكتبها تحت نوعك مع جسمها."));
    }
    (t.fields, t.methods, t.parents) = (fields, methods, Vec::new());
    Ok(())
}
