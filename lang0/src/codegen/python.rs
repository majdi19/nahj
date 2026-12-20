//! نهج -> Python 3 (spike). A deterministic transpiler: the output is plain, readable Python 3.10+
//! (dataclasses, `match`, f-strings) plus a tiny prelude that is only included when used.
//!
//! Design notes (see `spikes/topy.md` for the measured results and the list of known differences):
//! - Arabic names are transliterated by a fixed table (`علامة` -> `alama`), collision-safe; the Arabic
//!   name is kept as a trailing comment on definitions.
//! - A small flow-insensitive type inference (ints, strings, bools, lists, structs ...) lets common
//!   code stay clean (`print(x)`, `f"{x}"`); unknown types go through `_nahj_show`.
//! - 1-based positions become 0-based (`عنصر N من L` -> `L[N - 1]`), inclusive ranges become `range`.
//! - Value semantics: a `copy.deepcopy` is inserted only where an aliased container is mutated in place.
//! - Unsupported constructs give an Arabic error with a span (codes T001..T007).
//!
//! Error codes: T001 unsupported builtin/word, T002 `حاول` where it cannot be hoisted, T003 in-out call
//! used as a value, T004 ambiguous word (field/method vs function), T005 unsupported pattern/match shape,
//! T006 module/library not supported, T007 other unsupported construct.

use crate::smap::SMap;
use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::diag::Diagnostic;
use crate::lexer::normalize_ident;
use crate::parser::{FALLBACK_FN, FILTER_FN, RANGE_FN, REPEAT_VAR, SAY_FN};
use crate::span::{FileId, Span};

mod expr;
mod infer;
mod stmt;
#[cfg(test)]
mod tests;

use infer::Ty;

/// Transpiler options.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// Codeforces-style: fast `sys.stdin` input, no prompts, code wrapped in `main()` when safe.
    pub contest: bool,
    /// Identical error behaviour for non-boolean conditions (slightly noisier code).
    pub strict: bool,
}

pub fn transpile_source(src: &str, file: FileId, opts: Options) -> Result<String, Vec<Diagnostic>> {
    let prog = crate::parser::parse(src, file)?;
    transpile(&prog, opts)
}

pub fn transpile(prog: &Program, opts: Options) -> Result<String, Vec<Diagnostic>> {
    let mut g = Gen::new(opts);
    g.collect(prog);
    g.run_inference(prog);
    g.generate(prog);
    if g.errs.is_empty() {
        Ok(g.assemble())
    } else {
        Err(g.errs)
    }
}

// ---------------------------------------------------------------------------
// transliteration and names
// ---------------------------------------------------------------------------

fn tr_char(c: char) -> &'static str {
    match c {
        'ا' | 'أ' | 'آ' | 'ٱ' => "a",
        'إ' => "i",
        'ء' | 'ـ' => "",
        'ؤ' => "w",
        'ئ' => "y",
        'ب' => "b",
        'ت' => "t",
        'ث' => "th",
        'ج' => "j",
        'ح' => "h",
        'خ' => "kh",
        'د' => "d",
        'ذ' => "dh",
        'ر' => "r",
        'ز' => "z",
        'س' => "s",
        'ش' => "sh",
        'ص' => "s",
        'ض' => "d",
        'ط' => "t",
        'ظ' => "z",
        'ع' => "a",
        'غ' => "gh",
        'ف' => "f",
        'ق' => "q",
        'ك' => "k",
        'ل' => "l",
        'م' => "m",
        'ن' => "n",
        'ه' => "h",
        'ة' => "a",
        'و' => "w",
        'ي' => "y",
        'ى' => "a",
        _ => "",
    }
}

const PY_RESERVED: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else",
    "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise",
    "return", "try", "while", "with", "yield", "match", "case", "self", "print", "len", "list", "dict", "set", "str", "int", "float",
    "bool", "range", "sum", "min", "max", "abs", "sorted", "map", "input", "copy", "sys", "re", "os", "math", "random", "type", "id",
    "object", "iter", "next", "all", "any", "round", "zip", "open", "main", "dataclass", "Any", "Ok", "Err", "Some", "Nothing", "NOTHING",
    "Decimal", "filter", "reversed", "enumerate", "tuple", "format", "repr", "super", "slice", "vars", "dir", "hash", "chr", "ord",
];

/// A sorted set of a few short strings (import lines, prelude section names): a Vec, not a BTreeSet, which would add its own
/// compiled copy of the tree code for just these two uses.
#[derive(Default)]
struct StrSet(Vec<String>);

impl StrSet {
    fn insert(&mut self, s: &str) {
        if let Err(i) = self.0.binary_search_by(|x| x.as_str().cmp(s)) {
            self.0.insert(i, s.to_string());
        }
    }
    fn contains(&self, s: &str) -> bool {
        self.0.binary_search_by(|x| x.as_str().cmp(s)).is_ok()
    }
    fn iter(&self) -> std::slice::Iter<'_, String> {
        self.0.iter()
    }
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

pub fn translit(name: &str) -> String {
    let mut out = String::new();
    let name = match name.strip_prefix("ال") {
        Some(rest) if rest.chars().count() > 1 => rest,
        _ => name,
    };
    // single-letter names: the usual math reading (س = x, ص = y, ع = i)
    match name {
        "س" => return "x".to_string(),
        "ص" => return "y".to_string(),
        "ع" => return "i".to_string(),
        _ => {}
    }
    for c in name.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            out.push(c);
        } else if ('٠'..='٩').contains(&c) {
            out.push(char::from(b'0' + (c as u32 - '٠' as u32) as u8));
        } else {
            out.push_str(tr_char(c));
        }
    }
    if out.is_empty() {
        out.push('v');
    }
    let first = out.chars().next().unwrap();
    if first.is_ascii_digit() || first == '_' {
        out.insert(0, 'v');
    }
    if PY_RESERVED.contains(&out.as_str()) {
        out.push('_');
    }
    out
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_ascii_uppercase().to_string() + c.as_str(),
        None => String::new(),
    }
}

/// `الطالب` -> `طالب` and `طالب` -> `الطالب` (the reference rule for names).
fn al_alts(name: &str) -> Vec<String> {
    match name.strip_prefix("ال") {
        Some(rest) if !rest.is_empty() => vec![rest.to_string()],
        Some(_) => vec![],
        None => vec![format!("ال{name}")],
    }
}

/// Canonical key of a name for type/mutation bookkeeping: without a leading `ال`.
fn canon(name: &str) -> String {
    match name.strip_prefix("ال") {
        Some(rest) if !rest.is_empty() => rest.to_string(),
        _ => name.to_string(),
    }
}

fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
            'ى' => 'ي',
            'ة' => 'ه',
            c => c,
        })
        .collect()
}

#[derive(Default)]
struct Names {
    glob: SMap<String>,
    glob_used: HashSet<String>,
    attr: SMap<String>,
    attr_used: HashSet<String>,
}

fn unique(base: String, used: &HashSet<String>) -> String {
    if !used.contains(&base) {
        return base;
    }
    let mut i = 2;
    loop {
        let c = format!("{base}_{i}");
        if !used.contains(&c) {
            return c;
        }
        i += 1;
    }
}

impl Names {
    fn global(&mut self, ar: &str, class: bool) -> String {
        if let Some(p) = self.glob.get(ar) {
            return p.clone();
        }
        let mut b = translit(ar);
        if class {
            b = capitalize(&b);
            if PY_RESERVED.contains(&b.as_str()) {
                b.push('_');
            }
        }
        let p = unique(b, &self.glob_used);
        self.glob_used.insert(p.clone());
        self.glob.insert(ar.to_string(), p.clone());
        p
    }
    fn attr(&mut self, ar: &str) -> String {
        if let Some(p) = self.attr.get(ar) {
            return p.clone();
        }
        let p = unique(translit(ar), &self.attr_used);
        self.attr_used.insert(p.clone());
        self.attr.insert(ar.to_string(), p.clone());
        p
    }
}

// ---------------------------------------------------------------------------
// program information
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct FnG {
    py: String,
    def: FnDef,
    param_py: Vec<String>,
}

#[derive(Clone)]
struct MethodG {
    py: String,
    def: FnDef,
}

#[derive(Clone)]
struct TypeG {
    py: String,
    def: TypeDef,
    methods: SMap<MethodG>,
}

#[derive(Clone)]
struct VariantG {
    enum_name: String,
    name: String,
    py: String,
    fields: Vec<String>,
}

#[derive(Clone)]
struct VarInfo {
    py: String,
    mutable: bool,
    /// function depth where it lives (0 = module level)
    depth: usize,
}

struct Frame {
    scopes: Vec<SMap<VarInfo>>,
    ar_py: SMap<String>,
    used: HashSet<String>,
    is_fn: bool,
    tmp: usize,
    /// python names of parameters (and the receiver) that were not copied on entry
    params: HashSet<String>,
}

impl Frame {
    fn new(is_fn: bool) -> Frame {
        Frame { scopes: vec![SMap::new()], ar_py: SMap::new(), used: HashSet::new(), is_fn, tmp: 0, params: HashSet::new() }
    }
}

enum Res {
    Var(VarInfo),
    Fn(String),
    Type(String),
    Variant(VariantG),
    Builtin(&'static str),
    None,
}

pub(super) struct Gen {
    opts: Options,
    errs: Vec<Diagnostic>,
    names: Names,
    fns: SMap<FnG>,
    types: SMap<TypeG>,
    variants: SMap<Vec<VariantG>>,
    /// all field names (arabic, exact) of types and variants
    field_names: HashSet<String>,
    /// method name -> [(type, mutating)]
    method_names: SMap<Vec<(String, bool)>>,
    mutating_fns: HashSet<String>,
    mutated: HashSet<String>,
    main_mutated: HashSet<String>,
    /// names that are re-assigned, re-bound or bound in a loop (lambdas must capture them by value)
    reassigned: HashSet<String>,
    recursive: bool,
    /// python names (and `_2.._4` variants) that module-level variables may take: parameters avoid them
    module_bases: HashSet<String>,
    /// `استخدم رياضيات` present: the module names (جا، جتا، لو، باي ...) exist
    use_math: bool,
    /// `استخدم بتات` was seen (page 09)
    use_bits: bool,
    /// does the program mutate anything in place anywhere?
    any_mutation: bool,
    /// canonical names mentioned by the statements after the one being generated (same block)
    later: Option<HashSet<String>>,
    // inference results
    tys: SMap<Ty>,
    /// by canonical name, in the whole program: the smallest whole number a variable of this name can hold (None = not known)
    lows: SMap<Option<i64>>,
    lows_changed: bool,
    /// late rounds: a bound that still gets smaller is given up
    lows_widen: bool,
    fn_ret: SMap<Ty>,
    fn_params: SMap<Vec<Ty>>,
    field_ty: SMap<Ty>,
    method_ret: SMap<Ty>,
    method_params: SMap<Vec<Ty>>,
    scope_name: String,
    // generation state
    out: Vec<String>,
    ind: usize,
    frames: Vec<Frame>,
    module_used: HashSet<String>,
    imports: StrSet,
    sections: StrSet,
    fstr: usize,
    nohoist: usize,
    inout: Option<(String, bool)>,
    reads_globals: bool,
    decls: Vec<String>,
    main_lines: Vec<String>,
}

impl Gen {
    fn new(opts: Options) -> Gen {
        Gen {
            opts,
            errs: vec![],
            names: Names::default(),
            fns: SMap::new(),
            types: SMap::new(),
            variants: SMap::new(),
            field_names: HashSet::new(),
            method_names: SMap::new(),
            mutating_fns: HashSet::new(),
            mutated: HashSet::new(),
            main_mutated: HashSet::new(),
            reassigned: HashSet::new(),
            recursive: false,
            module_bases: HashSet::new(),
            use_math: false,
            use_bits: false,
            any_mutation: false,
            later: None,
            tys: SMap::new(),
            lows: SMap::new(),
            lows_changed: false,
            lows_widen: false,
            fn_ret: SMap::new(),
            fn_params: SMap::new(),
            field_ty: SMap::new(),
            method_ret: SMap::new(),
            method_params: SMap::new(),
            scope_name: String::new(),
            out: vec![],
            ind: 0,
            frames: vec![],
            module_used: HashSet::new(),
            imports: StrSet::default(),
            sections: StrSet::default(),
            fstr: 0,
            nohoist: 0,
            inout: None,
            reads_globals: false,
            decls: vec![],
            main_lines: vec![],
        }
    }

    fn err(&mut self, code: &'static str, span: Span, msg: impl Into<String>, help: &str) {
        let mut d = Diagnostic::error(code, span, msg);
        if !help.is_empty() {
            d = d.with_help(help.to_string());
        }
        self.errs.push(d);
    }

    fn need(&mut self, sec: &'static str) {
        self.sections.insert(sec);
    }

    fn import(&mut self, imp: &'static str) {
        self.imports.insert(imp);
    }

    // ------------------------------------------------------------ collection pass

    fn collect(&mut self, prog: &Program) {
        let mut mod_names = vec![];
        scan_module_binds(&prog.stmts, &mut mod_names);
        for n in mod_names {
            let b = translit(&n);
            for i in 2..=4 {
                self.module_bases.insert(format!("{b}_{i}"));
            }
            self.module_bases.insert(b);
        }
        self.collect_block(&prog.stmts);
        // mutation roots
        let mut m = HashSet::new();
        self.mut_roots_block(&prog.stmts, &mut m);
        self.main_mutated = m;
        let defs: Vec<FnDef> = self.fns.values().map(|f| f.def.clone()).collect();
        let mdefs: Vec<FnDef> = self.types.values().flat_map(|t| t.methods.values().map(|m| m.def.clone())).collect();
        let mut any = !self.main_mutated.is_empty();
        for d in defs.iter().chain(mdefs.iter()) {
            let mut m = HashSet::new();
            self.mut_roots_block(&d.body, &mut m);
            any |= !m.is_empty();
        }
        self.any_mutation = any;
        let mut counts: HashMap<String, usize> = HashMap::new();
        let mut re = HashSet::new();
        scan_rebinds(&prog.stmts, false, &mut counts, &mut re);
        for d in &defs {
            scan_rebinds(&d.body, false, &mut counts, &mut re);
        }
        for d in &mdefs {
            scan_rebinds(&d.body, false, &mut counts, &mut re);
        }
        for (n, c) in counts {
            if c > 1 {
                re.insert(n);
            }
        }
        self.reassigned = re;
        self.recursive = self.detect_recursion(&defs, &mdefs);
    }

    fn detect_recursion(&self, defs: &[FnDef], mdefs: &[FnDef]) -> bool {
        // call graph over user functions and type methods (both called by name); a cycle means recursion
        let mut graph: HashMap<String, HashSet<String>> = HashMap::new();
        let method_names: HashSet<&str> = mdefs.iter().map(|d| d.name.name.as_str()).collect();
        for d in defs.iter().chain(mdefs.iter()) {
            let mut names = vec![];
            names_in_block(&d.body, &mut names);
            let calls: HashSet<String> = names.into_iter().filter(|n| self.fns.contains_key(n) || method_names.contains(n.as_str())).collect();
            graph.entry(d.name.name.clone()).or_default().extend(calls);
        }
        fn reaches(g: &HashMap<String, HashSet<String>>, from: &str, target: &str, seen: &mut HashSet<String>) -> bool {
            for n in g.get(from).into_iter().flatten() {
                if n == target {
                    return true;
                }
                if seen.insert(n.clone()) && reaches(g, n, target, seen) {
                    return true;
                }
            }
            false
        }
        graph.keys().any(|k| reaches(&graph, k, k, &mut HashSet::new()))
    }

    fn collect_block(&mut self, stmts: &[Stmt]) {
        for s in stmts {
            match &s.kind {
                StmtKind::Use { path } if path.first().map_or(false, |p| matches!(fold(&p.name).as_str(), wpf!(mod.math))) => self.use_math = true,
                StmtKind::Use { path } if path.first().map_or(false, |p| matches!(fold(&p.name).as_str(), wpf!(mod.bits))) => self.use_bits = true,
                StmtKind::Fn(d) => self.collect_fn(d),
                StmtKind::Type(t) if !t.of_enum => {
                    let py = self.names.global(&t.name.name, true);
                    self.module_used.insert(py.clone());
                    let mut methods = SMap::new();
                    for f in &t.fields {
                        self.field_names.insert(f.name.name.clone());
                        self.names.attr(&f.name.name);
                    }
                    for m in &t.methods {
                        let mpy = self.names.attr(&m.def.name.name);
                        let mutating = m.mutating || m.def.mutating;
                        self.method_names.get_or_default(&m.def.name.name).push((t.name.name.clone(), mutating));
                        methods.insert(m.def.name.name.clone(), MethodG { py: mpy, def: m.def.clone() });
                        self.collect_block(&m.def.body);
                    }
                    self.types.insert(t.name.name.clone(), TypeG { py, def: t.clone(), methods });
                }
                StmtKind::Enum(e) => {
                    for v in &e.variants {
                        let py = self.names.global(&v.name.name, true);
                        self.module_used.insert(py.clone());
                        let fields: Vec<String> = v.fields.iter().map(|f| f.name.name.clone()).collect();
                        for f in &fields {
                            self.field_names.insert(f.clone());
                            self.names.attr(f);
                        }
                        self.variants.get_or_default(&v.name.name).push(VariantG {
                            enum_name: e.name.name.clone(),
                            name: v.name.name.clone(),
                            py,
                            fields,
                        });
                    }
                }
                StmtKind::If { branches, else_block } => {
                    for (_, b) in branches {
                        self.collect_block(b);
                    }
                    if let Some(b) = else_block {
                        self.collect_block(b);
                    }
                }
                StmtKind::While { body, .. } | StmtKind::For { body, .. } => self.collect_block(body),
                StmtKind::Match { arms, .. } => {
                    for a in arms {
                        self.collect_block(&a.body);
                    }
                }
                _ => {}
            }
        }
    }

    fn collect_fn(&mut self, d: &FnDef) {
        let py = self.names.global(&d.name.name, false);
        self.module_used.insert(py.clone());
        let mut used = self.module_bases.clone();
        let mut param_py = vec![];
        for p in &d.params {
            let b = unique(translit(&p.name.name), &used);
            used.insert(b.clone());
            param_py.push(b);
        }
        if d.mutating {
            self.mutating_fns.insert(d.name.name.clone());
        }
        self.fns.insert(d.name.name.clone(), FnG { py, def: d.clone(), param_py });
        self.collect_block(&d.body);
    }

    /// Roots of places that are mutated IN PLACE (append, field assignment, in-out calls ...).
    fn mut_roots_block(&self, stmts: &[Stmt], out: &mut HashSet<String>) {
        for s in stmts {
            match &s.kind {
                StmtKind::Bind { value, .. } => self.mut_roots_expr(value, out),
                StmtKind::Assign { target, value, .. } => {
                    if !matches!(target.kind, ExprKind::Name(_)) {
                        if let Some(r) = place_root(target) {
                            out.insert(canon(&r));
                        }
                    }
                    self.mut_roots_expr(value, out);
                }
                StmtKind::Expr(e) => self.mut_roots_expr(e, out),
                StmtKind::If { branches, else_block } => {
                    for (c, b) in branches {
                        self.mut_roots_expr(c, out);
                        self.mut_roots_block(b, out);
                    }
                    if let Some(b) = else_block {
                        self.mut_roots_block(b, out);
                    }
                }
                StmtKind::While { cond, body, .. } => {
                    self.mut_roots_expr(cond, out);
                    self.mut_roots_block(body, out);
                }
                StmtKind::For { iter, body, .. } => {
                    self.mut_roots_expr(iter, out);
                    self.mut_roots_block(body, out);
                }
                StmtKind::Return(Some(e)) => self.mut_roots_expr(e, out),
                StmtKind::Match { scrutinee, arms } => {
                    self.mut_roots_expr(scrutinee, out);
                    for a in arms {
                        self.mut_roots_block(&a.body, out);
                    }
                }
                _ => {}
            }
        }
    }

    fn mut_roots_expr(&self, e: &Expr, out: &mut HashSet<String>) {
        match &e.kind {
            ExprKind::Call { callee, args } => {
                if let ExprKind::Name(h) = &callee.kind {
                    let f = fold(&h.name);
                    let place_arg: Option<&Arg> = match f.as_str() {
                        wpf!(fn.append) => args.iter().find(|a| a.name.as_ref().map_or(false, |n| n.name == wn!(kw.to))),
                        wpf!(fn.remove) => args.iter().find(|a| a.name.as_ref().map_or(false, |n| n.name == wn!(kw.from))),
                        wpf!(fn.put) => args.iter().find(|a| a.name.as_ref().map_or(false, |n| n.name == wn!(kw.in))),
                        _ if h.name == crate::parser::PUT_HIDDEN => args.iter().find(|a| a.name.as_ref().map_or(false, |n| n.name == wn!(kw.in))),
                        wpf!(fn.sort) | wpf!(fn.reverse) => args.iter().find(|a| a.name.is_none()),
                        _ => None,
                    };
                    let user_inout = self.mutating_fns.contains(&h.name) || self.method_names.get(&h.name).map_or(false, |v| v.iter().any(|x| x.1));
                    let place_arg = place_arg.or_else(|| if user_inout { args.iter().find(|a| a.name.is_none()) } else { None });
                    if let Some(a) = place_arg {
                        if let Some(r) = place_root(&a.value) {
                            out.insert(canon(&r));
                        }
                    }
                }
                self.mut_roots_expr(callee, out);
                for a in args {
                    self.mut_roots_expr(&a.value, out);
                }
            }
            ExprKind::Unary { expr, .. } => self.mut_roots_expr(expr, out),
            ExprKind::Binary { left, right, .. } => {
                self.mut_roots_expr(left, out);
                self.mut_roots_expr(right, out);
            }
            ExprKind::List(items) => items.iter().for_each(|x| self.mut_roots_expr(x, out)),
            ExprKind::Dict(ps) => ps.iter().for_each(|(k, v)| {
                self.mut_roots_expr(k, out);
                self.mut_roots_expr(v, out)
            }),
            ExprKind::Try(x) => self.mut_roots_expr(x, out),
            ExprKind::Lambda { body, .. } => self.mut_roots_expr(body, out),
            ExprKind::Cond { cond, then, other } => {
                self.mut_roots_expr(cond, out);
                self.mut_roots_expr(then, out);
                self.mut_roots_expr(other, out);
            }
            ExprKind::Str(parts) => {
                for p in parts {
                    if let StrPart::Expr(x) = p {
                        self.mut_roots_expr(x, out)
                    }
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ name resolution

    fn builtin_id(&self, name: &str) -> Option<&'static str> {
        if name == crate::parser::INDEX_FN {
            return Some("index");
        }
        if name == crate::parser::PUT_HIDDEN {
            return Some("put");
        }
        let f = fold(name);
        Some(match f.as_str() {
            wpf!(fn.say) | wpf!(fn.print) => "say",
            wpf!(fn.ask) => "ask",
            wpf!(fn.ask_number) => "asknum",
            wpf!(fn.len) | wpf!(fn.count) => "len",
            wpf!(fn.int) => "int",
            wpf!(fn.float) => "float",
            wpf!(fn.text) => "text",
            wpf!(fn.sum) => "sum",
            wpf!(fn.avg) => "avg",
            wpf!(fn.max) => "max",
            wpf!(fn.min) => "min",
            wpf!(fn.abs) => "abs",
            wpf!(fn.round) => "round",
            wpf!(fn.first) => "first",
            wpf!(fn.last) => "last",
            wpf!(fn.item) => "item",
            wpf!(fn.sorted) => "sorted",
            wpf!(fn.reversed) => "reversed",
            wpf!(fn.contains) => "contains",
            wpf!(fn.map) => "map",
            wpf!(fn.join) => "join",
            wpf!(fn.append) => "append",
            wpf!(fn.remove) => "remove",
            wpf!(fn.sort) => "sort",
            wpf!(fn.reverse) => "reverse",
            wpf!(fn.put) => "put",
            wpf!(fn.value) => "value",
            wpf!(fn.keys) => "keys",
            wpf!(fn.values) => "values",
            wpf!(fn.split) => "split",
            wpf!(fn.lines) => "lines",
            wpf!(fn.trim) => "trim",
            wpf!(fn.replace) => "replace",
            wpf!(fn.chars) => "chars",
            wpf!(fn.starts) => "starts",
            wpf!(fn.ends) => "ends",
            wpf!(fn.succeeded) => "succeeded",
            wpf!(fn.type_of) => "typeof",
            wpf!(fn.ord) => "ord",
            wpf!(fn.chr) => "chr",
            wpf!(fn.upper) => "upper",
            wpf!(fn.lower) => "lower",
            wpf!(fn.slice) => "slice",
            wpf!(lib.files.read) => "read",
            wpf!(lib.files.write) => "write",
            wpf!(lib.files.append) => "append_file",
            wpf!(lib.files.exists) => "exists",
            wpf!(lib.files.read_lines) => "readlines",
            wpf!(fn.sqrt) => "sqrt",
            wpf!(lib.math.random) => "random",
            wpf!(kw.success) => "ok",
            wpf!(kw.fail) => "fail",
            wpf!(variant.some) => "some",
            wpf!(lib.math.sin) if self.use_math => "sin",
            wpf!(lib.math.cos) if self.use_math => "cos",
            wpf!(lib.math.tan) if self.use_math => "tan",
            wpf!(lib.math.ln) if self.use_math => "ln",
            wpf!(lib.math.log10) if self.use_math => "log10",
            wpf!(lib.math.floor) if self.use_math => "floor",
            wpf!(lib.math.factorial) => "factorial",
            wpf!(lib.math.ceil) if self.use_math => "ceil",
            wpf!(lib.math.pi) if self.use_math => "pi",
            wpf!(lib.math.e) if self.use_math => "e",
            wpf!(lib.bits.and) if self.use_bits => "&",
            wpf!(lib.bits.or) if self.use_bits => "|",
            wpf!(lib.bits.xor) if self.use_bits => "^",
            wpf!(lib.bits.not) if self.use_bits => "~",
            wpf!(lib.bits.length) if self.use_bits => "bit_length",
            wpf!(lib.bits.wrap) | wpf!(lib.bits.narrow) | wpf!(lib.bits.left) | wpf!(lib.bits.right) | wpf!(lib.bits.bit) if self.use_bits => "bits",
            wpf!(lib.arduino.on) | wpf!(lib.arduino.off) | wpf!(lib.arduino.wait) | wpf!(lib.arduino.set) | wpf!(lib.arduino.analog) | wpf!(lib.arduino.counter) | wpf!(lib.danger.read) | wpf!(lib.danger.write) => "arduino",
            wpf!(lib.python.import) | wpf!(lib.python.call) | wpf!(lib.python.attr) => "pybridge",
            _ => return None,
        })
    }

    fn lookup_var(&self, name: &str) -> Option<VarInfo> {
        for fr in self.frames.iter().rev() {
            for sc in fr.scopes.iter().rev() {
                if let Some(v) = sc.get(name) {
                    return Some(v.clone());
                }
            }
        }
        None
    }

    fn resolve(&self, name: &str) -> (Res, String) {
        let mut spellings = vec![name.to_string()];
        spellings.extend(al_alts(name));
        for n in &spellings {
            if let Some(v) = self.lookup_var(n) {
                return (Res::Var(v), n.clone());
            }
            if self.fns.contains_key(n) {
                return (Res::Fn(n.clone()), n.clone());
            }
            if self.types.contains_key(n) {
                return (Res::Type(n.clone()), n.clone());
            }
            if let Some(vs) = self.variants.get(n) {
                return (Res::Variant(vs[vs.len() - 1].clone()), n.clone());
            }
            if n == wn!(variant.none) {
                return (Res::Builtin("nothing"), n.clone());
            }
            if let Some(b) = self.builtin_id(n) {
                return (Res::Builtin(b), n.clone());
            }
        }
        (Res::None, name.to_string())
    }

    fn cur(&mut self) -> &mut Frame {
        self.frames.last_mut().unwrap()
    }

    fn depth(&self) -> usize {
        self.frames.len() - 1
    }

    fn push_scope(&mut self) {
        self.cur().scopes.push(SMap::new());
    }

    fn pop_scope(&mut self) {
        self.cur().scopes.pop();
    }

    /// Declares a variable in the current scope; returns (python name, is_new_definition).
    fn declare(&mut self, ar: &str, mutable: bool) -> (String, bool) {
        let depth = self.depth();
        if let Some(v) = self.cur().scopes.last().unwrap().get(ar) {
            let py = v.py.clone();
            self.cur().scopes.last_mut().unwrap().insert(ar.to_string(), VarInfo { py: py.clone(), mutable, depth });
            return (py, false);
        }
        let visible_outer = {
            let fr = self.frames.last().unwrap();
            fr.scopes.iter().any(|s| s.contains_key(ar))
        };
        let mut base = translit(ar);
        let existing = self.frames.last().unwrap().ar_py.get(ar).cloned();
        let module_used = &self.module_used;
        let py = {
            let fr = self.frames.last().unwrap();
            let taken = |n: &str| fr.used.contains(n) || module_used.contains(n);
            match existing {
                Some(p) if !visible_outer => p,
                _ => {
                    if !taken(&base) {
                        base
                    } else {
                        let mut i = 2;
                        loop {
                            let c = format!("{base}_{i}");
                            if !taken(&c) {
                                base = c;
                                break base;
                            }
                            i += 1;
                        }
                    }
                }
            }
        };
        let fr = self.cur();
        fr.used.insert(py.clone());
        if !fr.ar_py.contains_key(ar) {
            fr.ar_py.insert(ar.to_string(), py.clone());
        }
        fr.scopes.last_mut().unwrap().insert(ar.to_string(), VarInfo { py: py.clone(), mutable, depth });
        (py, true)
    }

    fn declare_as(&mut self, ar: &str, py: &str, mutable: bool) {
        let depth = self.depth();
        let fr = self.cur();
        fr.used.insert(py.to_string());
        fr.scopes.last_mut().unwrap().insert(ar.to_string(), VarInfo { py: py.to_string(), mutable, depth });
    }

    fn fresh_tmp(&mut self) -> String {
        let fr = self.cur();
        fr.tmp += 1;
        format!("_t{}", fr.tmp)
    }

    fn release_local(&mut self, name: &str) {
        self.cur().used.remove(name);
    }

    fn fresh_local(&mut self, base: &str) -> String {
        let module_used = self.module_used.clone();
        let fr = self.cur();
        let mut c = base.to_string();
        let mut i = 2;
        while fr.used.contains(&c) || module_used.contains(&c) {
            c = format!("{base}_{i}");
            i += 1;
        }
        fr.used.insert(c.clone());
        c
    }

    // ------------------------------------------------------------ output helpers

    fn emit(&mut self, line: impl AsRef<str>) {
        let l = format!("{}{}", "    ".repeat(self.ind), line.as_ref());
        self.out.push(l);
    }

    fn emit_comment_suffix(&self, ar: &str) -> String {
        format!("  # {ar}")
    }
}

/// Every name mentioned in a block (over-approximation, used for the call graph and captures).
fn names_in_block(stmts: &[Stmt], out: &mut Vec<String>) {
    use crate::interp::collect_names;
    for s in stmts {
        match &s.kind {
            StmtKind::Bind { value, .. } => collect_names(value, out),
            StmtKind::Assign { target, value, .. } => {
                collect_names(target, out);
                collect_names(value, out)
            }
            StmtKind::Expr(e) => collect_names(e, out),
            StmtKind::If { branches, else_block } => {
                for (c, b) in branches {
                    collect_names(c, out);
                    names_in_block(b, out);
                }
                if let Some(b) = else_block {
                    names_in_block(b, out);
                }
            }
            StmtKind::While { cond, body, .. } => {
                collect_names(cond, out);
                names_in_block(body, out)
            }
            StmtKind::For { iter, body, .. } => {
                collect_names(iter, out);
                names_in_block(body, out)
            }
            StmtKind::Return(Some(e)) => collect_names(e, out),
            StmtKind::Match { scrutinee, arms } => {
                collect_names(scrutinee, out);
                for a in arms {
                    names_in_block(&a.body, out);
                }
            }
            StmtKind::Fn(d) => names_in_block(&d.body, out),
            _ => {}
        }
    }
}

/// Names bound at module level (any nesting of blocks, but not inside functions or types).
fn scan_module_binds(stmts: &[Stmt], out: &mut Vec<String>) {
    for s in stmts {
        match &s.kind {
            StmtKind::Bind { name, .. } => out.push(name.name.clone()),
            StmtKind::If { branches, else_block } => {
                for (_, b) in branches {
                    scan_module_binds(b, out);
                }
                if let Some(b) = else_block {
                    scan_module_binds(b, out);
                }
            }
            StmtKind::While { body, .. } => scan_module_binds(body, out),
            StmtKind::For { var, body, .. } => {
                out.push(var.name.clone());
                scan_module_binds(body, out)
            }
            StmtKind::Match { arms, .. } => {
                for a in arms {
                    pattern_names(&a.pattern, out);
                    scan_module_binds(&a.body, out);
                }
            }
            _ => {}
        }
    }
}

fn pattern_names(p: &Pattern, out: &mut Vec<String>) {
    match p {
        Pattern::Name(id) => out.push(id.name.clone()),
        Pattern::Ctor { args, .. } => args.iter().for_each(|a| pattern_names(a, out)),
        Pattern::List(ps, _) => ps.iter().for_each(|a| pattern_names(a, out)),
        _ => {}
    }
}

fn scan_rebinds(stmts: &[Stmt], in_loop: bool, counts: &mut HashMap<String, usize>, re: &mut HashSet<String>) {
    for s in stmts {
        match &s.kind {
            StmtKind::Bind { name, .. } => {
                *counts.entry(canon(&name.name)).or_insert(0) += 1;
                if in_loop {
                    re.insert(canon(&name.name));
                }
            }
            StmtKind::Assign { target, .. } => {
                if let ExprKind::Name(id) = &target.kind {
                    re.insert(canon(&id.name));
                }
            }
            StmtKind::If { branches, else_block } => {
                for (_, b) in branches {
                    scan_rebinds(b, in_loop, counts, re);
                }
                if let Some(b) = else_block {
                    scan_rebinds(b, in_loop, counts, re);
                }
            }
            StmtKind::While { body, .. } => scan_rebinds(body, true, counts, re),
            StmtKind::For { var, body, .. } => {
                re.insert(canon(&var.name));
                scan_rebinds(body, true, counts, re)
            }
            StmtKind::Match { arms, .. } => {
                for a in arms {
                    scan_rebinds(&a.body, in_loop, counts, re);
                }
            }
            StmtKind::Fn(d) => scan_rebinds(&d.body, in_loop, counts, re),
            _ => {}
        }
    }
}

fn place_root(e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::Name(id) => Some(id.name.clone()),
        ExprKind::Field { object, .. } | ExprKind::Index { object, .. } => place_root(object),
        ExprKind::Call { callee, args } if matches!(&callee.kind, ExprKind::Name(_)) && args.len() == 1 && args[0].name.is_none() => {
            place_root(&args[0].value)
        }
        _ => None,
    }
}

/// Python source of a string literal with the given quote.
fn py_str(s: &str, q: char) -> String {
    let mut o = String::new();
    o.push(q);
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if c == q => {
                o.push('\\');
                o.push(c)
            }
            c if (c as u32) < 0x20 => o.push_str(&format!("\\x{:02x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push(q);
    o
}

/// The prelude sections that are needed, in file order, with their dependencies.
fn prelude_text(needed: &StrSet) -> String {
    const SRC: &str = include_str!(concat!(env!("OUT_DIR"), "/python_prelude.py"));
    let mut secs: Vec<(String, Vec<String>, String)> = vec![];
    for line in SRC.lines() {
        if let Some(h) = line.strip_prefix("#@") {
            let (name, deps) = match h.split_once('|') {
                Some((n, d)) => (n.trim().to_string(), d.split_whitespace().map(|s| s.to_string()).collect()),
                None => (h.trim().to_string(), vec![]),
            };
            secs.push((name, deps, String::new()));
        } else if let Some(last) = secs.last_mut() {
            last.2.push_str(line);
            last.2.push('\n');
        }
    }
    let mut want: HashSet<String> = needed.iter().map(|s| s.to_string()).collect();
    loop {
        let mut add = vec![];
        for (n, deps, _) in &secs {
            if want.contains(n) {
                for d in deps {
                    if !want.contains(d) {
                        add.push(d.clone());
                    }
                }
            }
        }
        if add.is_empty() {
            break;
        }
        want.extend(add);
    }
    // a program that adds or subtracts integers gets the integer class that checks `+` and `-`; the others the plain check
    if needed.iter().any(|s| *s == "plus") && want.remove("bigplain") {
        want.insert("bigadd".to_string());
    }
    let mut out = String::new();
    for (n, _, body) in &secs {
        if want.contains(n) {
            out.push_str(body.trim_matches('\n'));
            out.push_str("\n\n\n");
        }
    }
    out
}

#[allow(unused)]
const _KEEP: (&str, &str, &str, &str) = (SAY_FN, FILTER_FN, RANGE_FN, FALLBACK_FN);
#[allow(unused)]
const _KEEP2: &str = REPEAT_VAR;
#[allow(unused)]
fn _keep(_: &str) -> String {
    normalize_ident("")
}
