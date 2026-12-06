//! Abstract syntax tree (CONTRACT between parser and interpreter/checkers).
//! Every node carries a span for Arabic error messages.

use crate::span::Span;

#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct Ident {
    /// Normalized name.
    pub name: String,
    pub span: Span,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct Program {
    pub stmts: Vec<Stmt>,
}

pub type Block = Vec<Stmt>;

#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum StmtKind {
    /// `ليكن س = ...` (mutable=true) / `ثابت ط = ...` (mutable=false).
    /// `ty` is always None in the "نحو" syntax (no type annotations are written).
    Bind { mutable: bool, name: Ident, ty: Option<TypeExpr>, value: Expr },
    /// `س = ...` or `علامة الطالب = ...` (target = Name, or Call(Name field, [place]) chain).
    /// `op` is always `Set` in the "نحو" syntax.
    Assign { target: Expr, op: AssignOp, value: Expr },
    Expr(Expr),
    /// `إذا ...: ... وإلا إذا ...: ... وإلا: ...`
    If { branches: Vec<(Expr, Block)>, else_block: Option<Block> },
    /// `spec`: invariants / termination measure written right after the header (verifier only).
    While { cond: Expr, body: Block, spec: LoopSpec },
    /// `لكل س في ...` (also the desugar of `كرر N مرات` and `لكل س من أ إلى ب`, see parser.rs).
    For { var: Ident, iter: Expr, body: Block, spec: LoopSpec },
    Break,
    Continue,
    Return(Option<Expr>),
    Fn(FnDef),
    /// `نوع طالب:` fields then optional methods.
    Type(TypeDef),
    /// `تعداد شكل:` variants.
    Enum(EnumDef),
    /// `طابق ...:` arms.
    /// `حسب ...` with `حالة` arms; a trailing `وإلا` block becomes an arm with `Pattern::Wildcard`.
    Match { scrutinee: Expr, arms: Vec<MatchArm> },
    /// `استخدم ملفات` (module path; one element in "نحو").
    Use { path: Vec<Ident> },
    /// Unused by the "نحو" parser (no test syntax yet).
    Test { name: String, body: Block },
    /// `قانون ف [على ط32]` + `يشترط` / `يضمن` lines: a property of the function `ف` for the prover (`تحقق`) only. A normal run skips it.
    Law(LawDef),
    /// `مثال ف 2 مع 4 = 3`: an example that `تحقق` runs. A normal run skips it.
    Example(ExampleDef),
}

/// A law: what must hold for every input of the function `func` (its parameters, and `النتيجة` for its result).
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct LawDef {
    pub func: Ident,
    /// `على ط32`: the numbers of the proof are fixed-width integers that wrap (`None`: unbounded integers, as when running).
    pub width: Option<Width>,
    /// Extra assumptions (`يشترط`), on top of the function's own.
    pub requires: Vec<Expr>,
    /// The claims (`يضمن`), at least one.
    pub ensures: Vec<Expr>,
    pub span: Span,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(test, derive(Debug))]
pub struct Width {
    pub bits: u32,
    pub signed: bool,
    pub span: Span,
}

/// An example: `call` must give `expected`.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct ExampleDef {
    pub call: Expr,
    pub expected: Expr,
    pub span: Span,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(test, derive(Debug))]
pub enum AssignOp {
    Set,
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct FnDef {
    /// Always false in "نحو".
    pub public: bool,
    /// `عدّل` function/method: its first parameter (or the receiver) is in-out.
    pub mutating: bool,
    pub name: Ident,
    pub params: Vec<Param>,
    /// `ترجع نوع`
    pub ret: Option<TypeExpr>,
    pub body: Block,
    /// `يشترط COND` clauses (preconditions), in source order.
    pub requires: Vec<Expr>,
    /// `يضمن COND` clauses (postconditions; the result is named `النتيجة`).
    pub ensures: Vec<Expr>,
    pub span: Span,
}

/// Loop annotations for the verifier: `ثابت الحلقة COND` (any number) and `ينقص EXPR` (at most one).
#[derive(Clone, Default, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct LoopSpec {
    pub invariants: Vec<Expr>,
    pub decreases: Option<Expr>,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct Param {
    /// Preposition that introduces this parameter (`مع`, `إلى`, ...); None for the first parameter.
    pub prep: Option<String>,
    pub name: Ident,
    pub ty: Option<TypeExpr>,
    pub default: Option<Expr>,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct TypeDef {
    pub public: bool,
    pub name: Ident,
    pub fields: Vec<Field>,
    /// Methods declared inside the type block. Inside a method the receiver is
    /// the identifier `هذا`. A method may modify `هذا` only if `mutating`
    /// (written `متغير دالة ...`), and may only be called on a `متغير` binding.
    pub methods: Vec<Method>,
    /// `نوع T مثل A و B`: their fields and methods are copied in by `parser::inherit`.
    pub parents: Vec<Ident>,
    /// The method block of a `نوع T إما ...`: not a constructor, only the methods of that enum.
    pub of_enum: bool,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct Field {
    pub name: Ident,
    /// Always None in "نحو" (fields are untyped).
    pub ty: Option<TypeExpr>,
    pub default: Option<Expr>,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct Method {
    pub mutating: bool,
    /// The receiver's name in the body: `ال` + the type that wrote the method (an inherited one keeps its writer's).
    /// A method with an empty body is required: a type that is `مثل` this one has to write it.
    pub recv: String,
    pub def: FnDef,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct EnumDef {
    pub public: bool,
    pub name: Ident,
    pub variants: Vec<Variant>,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct Variant {
    pub name: Ident,
    /// Named payload fields: `دائرة لها نق`; empty for plain variants.
    pub fields: Vec<Field>,
}

/// Type syntax: `صحيح`, `قائمة[طالب]`, `نتيجة[قائمة[نص]، خطأ]`.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct TypeExpr {
    pub name: Ident,
    pub args: Vec<TypeExpr>,
    pub span: Span,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct MatchArm {
    pub pattern: Pattern,
    pub body: Block,
    pub span: Span,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum Pattern {
    /// `غير_ذلك` (or `_`): matches anything.
    Wildcard(Span),
    Int(i64, Span),
    /// An integer literal beyond `i64` (negative ones come from `-` before the literal).
    /// Decimal digits, with a leading `-` when negative (the parser folds `-` + literal here).
    BigInt(std::sync::Arc<str>, Span),
    Float(f64, Span),
    Str(String, Span),
    Bool(bool, Span),
    /// A bare name. If it names a known enum variant / constructor with no
    /// payload (e.g. `لا_شيء`, `أحمر`) it matches that; otherwise it binds.
    Name(Ident),
    /// `نجاح(س)`, `شكل.دائرة(ن)`, `بعض(_)`: constructor with payload patterns.
    /// `path` has 1 element (bare) or 2 (`تعداد.متغير`).
    Ctor { path: Vec<Ident>, args: Vec<Pattern>, span: Span },
    /// `[أ، ب]` exact-length list pattern.
    List(Vec<Pattern>, Span),
}

#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum StrPart {
    Text(String),
    Expr(Expr),
}

#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum ExprKind {
    Int(i64),
    /// An integer literal beyond `i64`.
    /// Decimal digits of an integer literal beyond `i64` (`-` is a `Unary` node around it). The number is built by the engine
    /// that runs it, so the converters and the formatter never carry a big-integer library.
    BigInt(std::sync::Arc<str>),
    Float(f64),
    /// String with interpolation parts.
    Str(Vec<StrPart>),
    Bool(bool),
    Name(Ident),
    List(Vec<Expr>),
    /// `قاموس "مفتاح" هو قيمة و ...`
    Dict(Vec<(Expr, Expr)>),
    Unary { op: UnaryOp, expr: Box<Expr> },
    Binary { op: BinOp, left: Box<Expr>, right: Box<Expr> },
    Call { callee: Box<Expr>, args: Vec<Arg> },
    /// Not produced by the "نحو" parser (field access is `Call(Name field, [object])`).
    Field { object: Box<Expr>, name: Ident },
    /// Not produced by the "نحو" parser (`عنصر ن من ق` is a Call).
    Index { object: Box<Expr>, index: Box<Expr> },
    /// `حاول X`: unwrap نجاح/بعض or return early with فشل/لا_شيء.
    Try(Box<Expr>),
    /// `س يعطي س + 1` (short anonymous function, single expression body).
    Lambda { params: Vec<Ident>, body: Box<Expr> },
    /// `قيمة إذا شرط وإلا قيمة`: only the chosen branch runs, in the surrounding scope (so `حاول` inside returns from the
    /// surrounding function, and it reads the same bindings as the line around it).
    Cond { cond: Box<Expr>, then: Box<Expr>, other: Box<Expr> },
}

#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct Arg {
    /// Named argument: constructor fields (`طالب له اسم "علي"` -> name `اسم`) and
    /// prepositional arguments (`أضف س إلى ق` -> name `إلى`). None = the first/only positional argument.
    pub name: Option<Ident>,
    pub value: Expr,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(test, derive(Debug))]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(test, derive(Debug))]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    IntDiv,
    Mod,
    Pow,
    Eq,
    NotEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    And,
    Or,
    /// `س في قائمة`
    In,
}
