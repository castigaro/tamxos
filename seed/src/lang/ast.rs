//! Syntax tree for TamXL v0.

pub type ExprId = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Space {
    Mem,
    Port,
    Mmio,
    Phys,
    /// Pointers to locals and parameters; they may not leave the frame.
    Frame,
    /// Guest-physical addresses (ADR 0088): never dereferenced, read once through a procedure, held only by locals and parameters.
    Guest,
    /// Pointers into an arena, indexing `Checked.arenas`; the checker alone creates this space.
    Arena(usize),
}

impl Space {
    /// The name of a built-in space; an arena space is printed with the arena's name by the checker.
    pub fn name(self) -> &'static str {
        match self {
            Space::Mem => "mem",
            Space::Port => "port",
            Space::Mmio => "mmio",
            Space::Phys => "phys",
            Space::Frame => "frame",
            Space::Guest => "guest",
            Space::Arena(_) => "arena",
        }
    }

    pub fn from_name(s: &str) -> Option<Space> {
        match s {
            "mem" => Some(Space::Mem),
            "port" => Some(Space::Port),
            "mmio" => Some(Space::Mmio),
            "phys" => Some(Space::Phys),
            "frame" => Some(Space::Frame),
            "guest" => Some(Space::Guest),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ctx {
    Boot,
    Irq,
    Thread,
    Any,
    /// Code on the other cores (ADR 0052): it reaches only statics declared `in core` and core-safe `any` procedures.
    Core,
    /// A thread's code (ADR 0066): it reaches only statics declared `shared` or `guarded by` a lock, and worker-safe `any` procedures.
    Worker,
    /// A lifetime declared by arenas, indexing `Checked.lifetimes`; the checker alone creates this context.
    Life(usize),
    /// A domain without arenas (ADR 0069), indexing `Checked.domains`; the checker alone creates this context.
    Domain(usize),
}

impl Ctx {
    /// The name of a built-in context; a lifetime is printed with its name by the checker.
    pub fn name(self) -> &'static str {
        match self {
            Ctx::Boot => "boot",
            Ctx::Irq => "irq",
            Ctx::Thread => "thread",
            Ctx::Any => "any",
            Ctx::Core => "core",
            Ctx::Worker => "worker",
            Ctx::Life(_) => "lifetime",
            Ctx::Domain(_) => "domain",
        }
    }

    pub fn from_name(s: &str) -> Option<Ctx> {
        match s {
            "boot" => Some(Ctx::Boot),
            "irq" => Some(Ctx::Irq),
            "thread" => Some(Ctx::Thread),
            "any" => Some(Ctx::Any),
            "core" => Some(Ctx::Core),
            "worker" => Some(Ctx::Worker),
            _ => None,
        }
    }

    /// A procedure of context `callee` may be called from context `caller`: `any` from all, `thread` also from `boot`, a lifetime also from `boot` and `thread`.
    pub fn callable_from(callee: Ctx, caller: Ctx) -> bool {
        callee == Ctx::Any
            || callee == caller
            || (callee == Ctx::Thread && caller == Ctx::Boot)
            || (matches!(callee, Ctx::Life(_)) && matches!(caller, Ctx::Boot | Ctx::Thread))
    }
}

/// A context as written after `in`: a built-in context, or a name the checker resolves to a lifetime.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CtxExpr {
    Known(Ctx),
    Named(String),
}

impl PartialEq<Ctx> for CtxExpr {
    fn eq(&self, other: &Ctx) -> bool {
        matches!(self, CtxExpr::Known(c) if c == other)
    }
}

#[derive(Clone, Debug)]
pub enum TypeExpr {
    Name(String),
    Ptr(Space, Box<TypeExpr>),
    /// `NAME@T` where `NAME` is not a built-in space; the checker resolves it to an arena.
    ArenaPtr(String, Box<TypeExpr>),
    Array(Box<TypeExpr>, Box<Expr>),
    Proc(Vec<TypeExpr>, Option<Box<TypeExpr>>, CtxExpr),
    /// The `secret` label on an integer or bool type.
    Secret(Box<TypeExpr>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    BitNot,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Shl,
    Shr,
    BitAnd,
    BitOr,
    BitXor,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

impl BinOp {
    pub fn is_comparison(self) -> bool {
        matches!(self, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge)
    }

    pub fn is_logical(self) -> bool {
        matches!(self, BinOp::And | BinOp::Or)
    }

    pub fn symbol(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
            BinOp::Shl => "<<",
            BinOp::Shr => ">>",
            BinOp::BitAnd => "&",
            BinOp::BitOr => "|",
            BinOp::BitXor => "xor",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::And => "and",
            BinOp::Or => "or",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub id: ExprId,
    pub line: u32,
    pub kind: ExprKind,
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    Int(u64),
    /// A floating-point literal in both formats (ADR 0111).
    Float(super::float::FloatLit),
    Bool(bool),
    Str(Vec<u8>),
    Name(String),
    Field(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
    Deref(Box<Expr>),
    AddrOf(Box<Expr>),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Cast(Box<Expr>, TypeExpr),
    Trust(TypeExpr, Box<Expr>),
    Call(Box<Expr>, Vec<Expr>),
    Sizeof(TypeExpr),
    Embed(String),
    ArrayLit(Vec<Expr>),
    /// `expr is Case`: whether a union holds the named case.
    Is(Box<Expr>, String),
    /// `expr is Case(name)`: the condition of `if` or `elif` that binds the payload as `name` for the body.
    IsBind(Box<Expr>, String, String),
}

#[derive(Clone, Debug)]
pub struct Stmt {
    pub id: ExprId,
    pub line: u32,
    pub kind: StmtKind,
}

#[derive(Clone, Debug)]
pub enum StmtKind {
    Bind { name: String, ty: Option<TypeExpr>, value: Option<Expr>, mutable: bool },
    /// `target <- value`, or with `op` the compound `target op= value` (M105), which evaluates the place once.
    Assign { target: Expr, value: Expr, op: Option<BinOp> },
    If { arms: Vec<(Expr, Vec<Stmt>)>, otherwise: Option<Vec<Stmt>> },
    /// A loop's `label` is the name written before it, which `break` and `continue` may name (M105).
    While { cond: Expr, body: Vec<Stmt>, label: Option<String> },
    Loop { body: Vec<Stmt>, label: Option<String> },
    /// `for name in from .. to`, or with `inclusive` `from ..= to`, with an optional constant `step` after `by` and `reverse` running from the top down (M106).
    For { name: String, from: Expr, to: Expr, inclusive: bool, step: Option<Expr>, reverse: bool, body: Vec<Stmt>, label: Option<String> },
    Break(Option<String>),
    Continue(Option<String>),
    Return(Option<Expr>),
    Expr(Expr),
    Match { subject: Expr, arms: Vec<MatchArm>, otherwise: Option<Vec<Stmt>> },
    /// `locked m do ... end` (ADR 0066): the calls `lock_take(&m)` and `lock_give(&m)` around the body, made by the parser; with `domain`, `enter d do ... end` (ADR 0069) with `domain_enter` and `domain_leave` of the domain's static.
    Locked { lock: String, take: Expr, give: Expr, body: Vec<Stmt>, domain: bool },
}

/// One `case` of a `match` with one or more items; `id` keys the slot of its binding, which needs a single case.
#[derive(Clone, Debug)]
pub struct MatchArm {
    pub id: ExprId,
    pub items: Vec<CaseItem>,
    pub bind: Option<String>,
    pub body: Vec<Stmt>,
    pub line: u32,
}

/// An item of a `case`: a case name of a union, or a constant with an optional end of a range, `lo .. hi` or with `inclusive` `lo ..= hi` (M106).
#[derive(Clone, Debug)]
pub struct CaseItem {
    pub lo: Expr,
    pub hi: Option<Expr>,
    pub inclusive: bool,
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub ty: TypeExpr,
}

#[derive(Clone, Debug)]
pub enum ProcBody {
    Code(Vec<Stmt>),
    Asm(String),
}

#[derive(Clone, Debug)]
pub struct ProcDecl {
    pub name: String,
    pub params: Vec<Param>,
    pub ret: Option<TypeExpr>,
    pub ctx: CtxExpr,
    pub body: ProcBody,
    pub line: u32,
    pub file: String,
    /// Interrupt vector of a `handler` declaration.
    pub vector: Option<Expr>,
}

#[derive(Clone, Debug)]
pub struct FieldDecl {
    pub name: String,
    pub ty: TypeExpr,
    pub align: Option<Expr>,
}

#[derive(Clone, Debug)]
pub struct RecordDecl {
    pub name: String,
    pub fields: Vec<FieldDecl>,
    pub line: u32,
    pub file: String,
}

/// `type Name = IntType`: a distinct integer type with the layout of its base type.
#[derive(Clone, Debug)]
pub struct TypeDecl {
    pub name: String,
    pub base: TypeExpr,
    pub line: u32,
    pub file: String,
}

/// A tagged union: named cases, each with an optional payload type.
#[derive(Clone, Debug)]
pub struct UnionDecl {
    pub name: String,
    pub cases: Vec<(String, Option<TypeExpr>)>,
    pub line: u32,
    pub file: String,
}

/// A static, or with `arena` an arena `name : [T; N] in lifetime`; both keep their declaration order in one list.
#[derive(Clone, Debug)]
pub struct StaticDecl {
    pub name: String,
    pub ty: TypeExpr,
    pub init: Option<Expr>,
    pub line: u32,
    pub file: String,
    /// The lifetime of an arena declaration; `ty` is then the array type `[T; N]`.
    pub arena: Option<String>,
    /// Declared `in core`: code on the other cores may use it.
    pub core: bool,
    /// Declared `shared`: threads use it, only through its address.
    pub shared: bool,
    /// Declared `guarded by` this lock: used only inside `locked` of it.
    pub guard: Option<String>,
    /// Declared `in` a domain (ADR 0069).
    pub domain: Option<String>,
}

/// `domain name after a, b` (ADR 0069): code of the domain may enter the domains after `after`.
#[derive(Clone, Debug)]
pub struct DomainDecl {
    pub name: String,
    pub after: Vec<String>,
    pub line: u32,
    pub file: String,
}

/// The static that holds who is inside a domain; the space keeps it apart from every name a program can write.
pub fn domain_static(name: &str) -> String {
    format!("domain {}", name)
}

#[derive(Clone, Debug)]
pub struct ConstDecl {
    pub name: String,
    pub ty: TypeExpr,
    pub value: Expr,
    pub line: u32,
    pub file: String,
}

#[derive(Clone, Debug, Default)]
pub struct Program {
    pub uses: Vec<(String, u32)>,
    pub types: Vec<TypeDecl>,
    pub records: Vec<RecordDecl>,
    pub unions: Vec<UnionDecl>,
    pub consts: Vec<ConstDecl>,
    pub statics: Vec<StaticDecl>,
    pub procs: Vec<ProcDecl>,
    pub domains: Vec<DomainDecl>,
}

impl Program {
    pub fn merge(&mut self, other: Program) {
        self.types.extend(other.types);
        self.records.extend(other.records);
        self.unions.extend(other.unions);
        self.consts.extend(other.consts);
        self.statics.extend(other.statics);
        self.procs.extend(other.procs);
        self.domains.extend(other.domains);
    }
}
