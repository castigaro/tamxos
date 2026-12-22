//! Checker: names, types, spaces, contexts, constants, record and union layouts, named integer types.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use super::ast::*;
use super::types::*;
use crate::target::Target;

/// The cpu intrinsics that exist only on x86-64; hlt, cli, sti and pause have a counterpart on every target (ADR 0119).
const X86_ONLY_CPU: [&str; 9] = ["lgdt", "lidt", "invlpg", "set_cr3", "cr3", "cr2", "rdtsc", "rdmsr", "wrmsr"];

type R<T> = Result<T, String>;

/// The sandbox bounds and trap slots, built-in zero statics after `sys_services` in this order (ADR 0017).
pub const SANDBOX_STATICS: [&str; 5] = ["sys_low", "sys_high", "sys_trap", "sys_call", "sys_index"];

#[derive(Clone, Debug)]
pub enum ConstVal {
    Int(Type, u64),
    Str(usize),
}

#[derive(Clone, Debug)]
pub enum StaticInit {
    Zero,
    Bytes(Vec<u8>),
    /// Pointer to a read-only blob (string or embed).
    Blob(usize),
    /// Pointer to a procedure.
    Proc(usize),
    /// The compiler-provided `handler_stubs` table.
    HandlerTable,
    /// The compiler-provided `kernel_end` address.
    KernelEnd,
}

#[derive(Clone, Debug)]
pub struct StaticInfo {
    pub name: String,
    pub ty: Type,
    pub size: u64,
    pub init: StaticInit,
}

#[derive(Clone, Debug)]
pub struct LocalInfo {
    pub name: String,
    pub ty: Type,
    pub mutable: bool,
}

#[derive(Clone, Debug)]
pub struct ProcInfo {
    pub name: String,
    pub sig: ProcSig,
    pub param_names: Vec<String>,
    pub locals: Vec<LocalInfo>,
    pub body: ProcBody,
    pub file: String,
    pub line: u32,
    pub vector: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameRef {
    Local(usize),
    Param(usize),
    Static(usize),
    Const,
    Proc(usize),
    /// An arena named as the base of `A[i]`.
    Arena(usize),
}

/// An arena: its lifetime, element type and count, and the indices of its two statics.
#[derive(Clone, Debug)]
pub struct ArenaInfo {
    pub name: String,
    pub life: usize,
    pub elem: Type,
    pub count: u64,
    /// The static `A.used`, the number of elements taken.
    pub counter: usize,
    /// The static `A`, the elements.
    pub elems: usize,
}

/// A lifetime: its arenas in declaration order and its roots in static order.
#[derive(Clone, Debug)]
pub struct LifetimeInfo {
    pub name: String,
    pub arenas: Vec<usize>,
    pub roots: Vec<usize>,
    /// The domain of the same name, when one is declared (ADR 0069).
    pub domain: Option<usize>,
}

/// A domain (ADR 0069): its name, the static that holds who is inside, the domains it may enter as bits, and its lifetime.
#[derive(Clone, Debug)]
pub struct DomainInfo {
    pub name: String,
    pub lock: usize,
    pub before: u64,
    pub life: Option<usize>,
}

/// The bit of the first core's statics in a procedure's reach; bits below it are domains.
const REACH_FIRST: u32 = 63;

/// The `arena.` intrinsics: `new` and `used` name an arena, `reset` a lifetime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArenaOp {
    New(usize),
    Used(usize),
    Reset(usize),
}

#[derive(Clone, Debug)]
pub struct Intrinsic {
    pub ns: &'static str,
    pub name: &'static str,
    pub params: Vec<Type>,
    pub ret: Type,
}

#[derive(Default)]
pub struct Checked {
    pub records: Vec<RecordLayout>,
    pub unions: Vec<UnionLayout>,
    /// Named integer and floating-point types in declaration order: the name and the base.
    pub named: Vec<(String, Base)>,
    pub statics: Vec<StaticInfo>,
    pub procs: Vec<ProcInfo>,
    pub blobs: Vec<Vec<u8>>,
    pub types: HashMap<ExprId, Type>,
    pub consts: HashMap<ExprId, u64>,
    pub names: HashMap<ExprId, NameRef>,
    pub blob_refs: HashMap<ExprId, usize>,
    pub bind_slots: HashMap<ExprId, usize>,
    pub for_slots: HashMap<ExprId, (usize, usize)>,
    /// The hidden local holding the subject's address, per `match` statement id.
    pub match_slots: HashMap<ExprId, usize>,
    /// The width of a range item of a value `match` (M106), per expression id of its first constant; 0 when it holds every value.
    pub case_widths: HashMap<ExprId, u64>,
    /// The local of a `case` binding, per arm id.
    pub arm_slots: HashMap<ExprId, usize>,
    /// The local of an `is Case(x)` binding, per expression id of the condition.
    pub is_slots: HashMap<ExprId, usize>,
    pub intrinsics: HashMap<ExprId, Intrinsic>,
    pub trust_count: usize,
    /// Arguments where a frame@ pointer was passed for a mem@ parameter.
    pub frame_escapes: usize,
    /// `trust` conversions whose operand is a secret value.
    pub declassify_count: usize,
    /// Secret values assigned or bound to a plain place.
    pub secret_stores: usize,
    /// Arguments where a secret@ pointer was passed for a plain mem@ parameter.
    pub secret_escapes: usize,
    /// Arenas in declaration order.
    pub arenas: Vec<ArenaInfo>,
    /// Lifetimes in the order their first arena is declared.
    pub lifetimes: Vec<LifetimeInfo>,
    /// Domains in declaration order.
    pub domains: Vec<DomainInfo>,
    /// The `arena.` intrinsic of a call, per expression id.
    pub arena_ops: HashMap<ExprId, ArenaOp>,
    /// Arguments where an arena pointer was passed for a mem@ parameter.
    pub arena_escapes: usize,
    pub entry: Option<usize>,
    /// Indexes into an array that the checker could not prove in range (ADR 0057): the blob of the file's name, the line, and whether the index may equal the length (`&a[i]`, a pointer to the end), per expression id.
    pub index_checks: HashMap<ExprId, (usize, u32, bool)>,
    /// Indexes into an array with a bound that the checker proved in range.
    pub index_proven: usize,
}

pub fn intrinsic(ns: &str, name: &str) -> Option<Intrinsic> {
    let u64t = Type::u64();
    let u32t = Type::Int(IntKind::U32);
    let u8p = Type::Ptr(Space::Mem, Box::new(Type::Int(IntKind::U8)));
    let (params, ret): (Vec<Type>, Type) = match (ns, name) {
        ("cpu", "hlt") | ("cpu", "cli") | ("cpu", "sti") | ("cpu", "pause") => (vec![], Type::Unit),
        ("cpu", "lgdt") | ("cpu", "lidt") | ("cpu", "invlpg") | ("cpu", "set_cr3") => (vec![u64t], Type::Unit),
        ("cpu", "cr3") | ("cpu", "cr2") | ("cpu", "rdtsc") => (vec![], u64t),
        ("cpu", "rdmsr") => (vec![u32t], u64t),
        ("cpu", "wrmsr") => (vec![u32t, u64t], Type::Unit),
        ("mem", "copy") => (vec![u8p.clone(), u8p, u64t], Type::Unit),
        ("mem", "set") => (vec![u8p, Type::Int(IntKind::U8), u64t], Type::Unit),
        ("sys", "write") => (vec![u8p, u64t.clone()], u64t),
        // The @unit parameter stands for a pointer of any element type into memory; check_args lets any such pointer fill it.
        ("sys", "call") => (vec![u64t.clone(), Type::Ptr(Space::Mem, Box::new(Type::Unit)), u64t.clone(), u64t.clone()], u64t),
        _ => return None,
    };
    let ns_static: &'static str = match ns {
        "cpu" => "cpu",
        "mem" => "mem",
        _ => "sys",
    };
    let name_static: &'static str = [
        "hlt", "cli", "sti", "pause", "lgdt", "lidt", "invlpg", "set_cr3", "cr3", "cr2", "rdtsc", "rdmsr", "wrmsr", "copy", "set",
        "write", "call",
    ]
    .iter()
    .find(|n| **n == name)
    .copied()?;
    Some(Intrinsic { ns: ns_static, name: name_static, params, ret })
}

/// A guest@ local (false, slot) or parameter (true, index) (ADR 0088).
type GuestKey = (bool, usize);

/// One step of a path into a guest place: a field, an element at a constant index, or an element at any index.
#[derive(Clone, PartialEq, Debug)]
enum GuestComp {
    Field(String),
    At(u64),
    Any,
}

/// The loop depth a guest@ binding was made at and the paths into it already used.
struct GuestState {
    depth: usize,
    used: Vec<Vec<GuestComp>>,
}

/// Whether two paths into one guest place may name the same bytes: they are apart only where both name distinct fields or distinct constant indexes.
fn guest_paths_overlap(a: &[GuestComp], b: &[GuestComp]) -> bool {
    for (x, y) in a.iter().zip(b) {
        match (x, y) {
            (GuestComp::Field(f), GuestComp::Field(g)) if f != g => return false,
            (GuestComp::At(i), GuestComp::At(j)) if i != j => return false,
            _ => {}
        }
    }
    true
}

fn is_guest(t: &Type) -> bool {
    matches!(t, Type::Ptr(Space::Guest, _))
}

const NO_FLOAT: &str = "floating point is only for programs";
const GUEST_DEREF: &str = "guest@ addresses cannot be dereferenced; read them through a procedure";
const GUEST_ONLY_LOCAL: &str = "guest@ pointers live only in locals and parameters";
const GUEST_RETURN: &str = "a guest@ pointer cannot be returned";

struct Checker {
    out: Checked,
    named_index: HashMap<String, usize>,
    record_decls: Vec<RecordDecl>,
    record_index: HashMap<String, usize>,
    layouts: Vec<Option<RecordLayout>>,
    layout_in_progress: HashSet<usize>,
    union_decls: Vec<UnionDecl>,
    union_index: HashMap<String, usize>,
    union_layouts: Vec<Option<UnionLayout>>,
    const_decls: HashMap<String, ConstDecl>,
    const_values: HashMap<String, ConstVal>,
    const_in_progress: HashSet<String>,
    static_index: HashMap<String, usize>,
    proc_index: HashMap<String, usize>,
    arena_index: HashMap<String, usize>,
    lifetime_index: HashMap<String, usize>,
    /// The lifetime each record holds pointers into, filled once rule 9 has passed.
    record_life: Vec<Option<usize>>,
    /// The lifetime each union holds pointers into, filled once rule 9 has passed.
    union_life: Vec<Option<usize>>,
    /// The lifetime of each static that is a root, per static index.
    root_of: HashMap<usize, usize>,
    file: String,
    locals: Vec<LocalInfo>,
    scopes: Vec<HashMap<String, usize>>,
    params: Vec<(String, Type)>,
    ctx: Ctx,
    ret: Type,
    loop_depth: usize,
    /// The labels of the enclosing loops, outermost first; one entry per level of `loop_depth` (M105).
    loop_labels: Vec<Option<String>>,
    in_proc: bool,
    /// Restricted mode of programs started by `run` (ADR 0016).
    restricted: bool,
    /// A kernel build from a manifest, which refuses floating point so the kernel never touches SSE (ADR 0111).
    no_float: bool,
    /// The machine the program is built for; x86-64 only features are refused for another (ADR 0119).
    target: Target,
    /// The procedure being checked.
    cur: usize,
    /// Statics declared `in core`.
    core_statics: HashSet<usize>,
    /// Per procedure, why it is not core-safe by its own body: a static outside core, a call through a value, a sys intrinsic.
    core_reason: Vec<Option<String>>,
    /// Per procedure, the procedures it calls by name.
    core_calls: Vec<Vec<usize>>,
    /// Calls from core procedures to any procedures: callee, file and line, checked once every body is known.
    core_pending: Vec<(usize, String, u32)>,
    /// Statics declared `shared`, and the lock of each static declared `guarded by` one (ADR 0066).
    shared_statics: HashSet<usize>,
    guard_of: HashMap<usize, usize>,
    /// The locks of the `locked` statements around the code being checked, with the loop depth at each.
    held: Vec<(usize, usize)>,
    /// Names that are the root of a place under `&`, where a shared static may stand.
    addr_roots: HashSet<ExprId>,
    /// Per procedure, why it is not worker-safe by its own body, and the calls from worker procedures to any procedures.
    worker_reason: Vec<Option<String>>,
    worker_pending: Vec<(usize, String, u32)>,
    /// The upper bound of each `for` counter whose range ends at a constant, per local.
    loop_bounds: HashMap<usize, u64>,
    /// The blob holding each file's base name, made at the file's first checked index.
    file_blobs: HashMap<String, usize>,
    /// Domains by name, the domain of each static in one, and the domain of each domain's own static (ADR 0069).
    domain_index: HashMap<String, usize>,
    static_domain: HashMap<usize, usize>,
    /// Plain statics of values that no code changes (ADR 0070): every context may read them.
    frozen: HashSet<usize>,
    lock_domain: HashMap<usize, usize>,
    /// Per procedure, the domains whose statics it reaches by its own body and calls, with bit REACH_FIRST for the first core's, and the domains it enters.
    reach: Vec<u64>,
    enters: Vec<u64>,
    /// Why a procedure has a bit of its reach or enters by its own body (bit 64 + d for entering d).
    reach_why: HashMap<(usize, u32), String>,
    /// Per any procedure, the procedures it calls by name outside `enter`, through which reach and enters spread.
    dom_calls: Vec<Vec<usize>>,
    /// Calls to any procedures from other contexts: callee, caller's context, file and line, checked once every body is known.
    domain_pending: Vec<(usize, Ctx, String, u32)>,
    /// The context around each `enter` being checked, innermost last.
    enter_outer: Vec<Ctx>,
    /// Per guest@ local or parameter (ADR 0088): the loop depth of its binding and the paths into it already used.
    guest_state: HashMap<GuestKey, GuestState>,
    /// The loop depth each `for` statement stands at, per counter local, for indexes into guest tables.
    for_depth: HashMap<usize, usize>,
    /// Names whose occurrence is no use of a guest@ binding: the root under `&`, the operands of a comparison, the target of an assignment.
    guest_skip: HashSet<ExprId>,
    /// Field and index nodes on the chain under `&`, where a guest@ base yields an address and no load.
    guest_path: HashSet<ExprId>,
}

/// Checks a program; the kernel entry `kmain` is required unless `require_entry` is false (host checks of single modules).
pub fn check(prog: &Program, embed_dir: &Path) -> R<Checked> {
    check_with(prog, embed_dir, true, false)
}

/// Checks the kernel of a manifest build: like `check`, and floating point is an error (ADR 0111).
pub fn check_kernel(prog: &Program, embed_dir: &Path) -> R<Checked> {
    check_all(prog, embed_dir, true, false, true, Target::X86_64)
}

/// Checks the kernel of a manifest build for `target`.
pub fn check_kernel_for(prog: &Program, embed_dir: &Path, target: Target) -> R<Checked> {
    check_all(prog, embed_dir, true, false, true, target)
}

/// Like `check_with`, for `target`.
/// Assembles every `asm proc` body for AArch64, since no code generator does yet (ADR 0128); errors carry the body's line like the x86 ones.
/// True when an asm body names a static or a procedure of the program; a body that names neither reaches no state of the program, so like an intrinsic it is core-safe, worker-safe and callable from every domain (ADR 0135).
fn asm_names_program(text: &str, names: &HashSet<String>) -> bool {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(|w| names.contains(w))
}

fn assemble_a64_bodies(prog: &Program) -> R<()> {
    let names: HashSet<&str> = prog.procs.iter().map(|p| p.name.as_str()).chain(prog.statics.iter().map(|s| s.name.as_str())).collect();
    for p in &prog.procs {
        if let ProcBody::Asm(body) = &p.body {
            crate::asm::assemble_a64(body, &format!("{}:{} (asm proc {})", p.file, p.line, p.name), 0, &|s| names.contains(s))?;
        }
    }
    Ok(())
}

pub fn check_for(prog: &Program, embed_dir: &Path, require_entry: bool, restricted: bool, target: Target) -> R<Checked> {
    check_all(prog, embed_dir, require_entry, restricted, false, target)
}

/// With `restricted`, `trust`, the hardware spaces, `asm proc`, `handler`, every `cpu` intrinsic but `pause`, the six built-in statics and non-zero literal pointers are errors.
pub fn check_with(prog: &Program, embed_dir: &Path, require_entry: bool, restricted: bool) -> R<Checked> {
    check_all(prog, embed_dir, require_entry, restricted, false, Target::X86_64)
}

fn check_all(prog: &Program, _embed_dir: &Path, require_entry: bool, restricted: bool, no_float: bool, target: Target) -> R<Checked> {
    let mut c = Checker {
        out: Checked::default(),
        named_index: HashMap::new(),
        record_decls: Vec::new(),
        record_index: HashMap::new(),
        layouts: Vec::new(),
        layout_in_progress: HashSet::new(),
        union_decls: Vec::new(),
        union_index: HashMap::new(),
        union_layouts: Vec::new(),
        const_decls: HashMap::new(),
        const_values: HashMap::new(),
        const_in_progress: HashSet::new(),
        static_index: HashMap::new(),
        proc_index: HashMap::new(),
        arena_index: HashMap::new(),
        lifetime_index: HashMap::new(),
        record_life: Vec::new(),
        union_life: Vec::new(),
        root_of: HashMap::new(),
        file: String::new(),
        locals: Vec::new(),
        scopes: Vec::new(),
        params: Vec::new(),
        ctx: Ctx::Any,
        ret: Type::Unit,
        loop_depth: 0,
        loop_labels: Vec::new(),
        in_proc: false,
        restricted,
        no_float,
        target,
        cur: 0,
        core_statics: HashSet::new(),
        shared_statics: HashSet::new(),
        guard_of: HashMap::new(),
        held: Vec::new(),
        addr_roots: HashSet::new(),
        worker_reason: Vec::new(),
        worker_pending: Vec::new(),
        core_reason: Vec::new(),
        core_calls: Vec::new(),
        core_pending: Vec::new(),
        loop_bounds: HashMap::new(),
        file_blobs: HashMap::new(),
        domain_index: HashMap::new(),
        static_domain: HashMap::new(),
        frozen: HashSet::new(),
        lock_domain: HashMap::new(),
        reach: Vec::new(),
        enters: Vec::new(),
        reach_why: HashMap::new(),
        dom_calls: Vec::new(),
        domain_pending: Vec::new(),
        enter_outer: Vec::new(),
        guest_state: HashMap::new(),
        for_depth: HashMap::new(),
        guest_skip: HashSet::new(),
        guest_path: HashSet::new(),
    };
    c.run(prog, require_entry)?;
    Ok(c.out)
}

fn err<T>(file: &str, line: u32, msg: impl Into<String>) -> R<T> {
    Err(format!("{}:{}: {}", file, line, msg.into()))
}

impl Checker {
    /// The message for a feature that only x86-64 has, `what` naming it with its verb.
    fn x86_only(&self, what: &str) -> String {
        format!("{} x86-64 only; this build targets {}", what, self.target.name())
    }

    /// The message for a feature a WebAssembly module cannot have (ADR 0158), `what` naming it with its verb.
    fn not_on_wasm(&self, what: &str) -> String {
        format!("{} not available on wasm32", what)
    }

    fn fail<T>(&self, line: u32, msg: impl Into<String>) -> R<T> {
        err(&self.file, line, msg)
    }

    fn run(&mut self, prog: &Program, require_entry: bool) -> R<()> {
        self.collect_types(prog)?;
        self.collect_records(prog)?;
        self.collect_unions(prog)?;
        self.collect_names(prog)?;
        self.collect_domains(prog)?;
        self.collect_consts(prog)?;
        for i in 0..self.record_decls.len() {
            self.ensure_layout(i)?;
        }
        for i in 0..self.union_decls.len() {
            self.ensure_union(i)?;
        }
        self.check_type_lifetimes()?;
        self.collect_procs(prog)?;
        self.collect_statics(prog)?;
        if self.target == Target::Aarch64 {
            assemble_a64_bodies(prog)?;
        }
        self.collect_frozen(prog);
        self.core_reason = vec![None; prog.procs.len()];
        self.worker_reason = vec![None; prog.procs.len()];
        self.core_calls = vec![Vec::new(); prog.procs.len()];
        self.reach = vec![0; prog.procs.len()];
        self.enters = vec![0; prog.procs.len()];
        self.dom_calls = vec![Vec::new(); prog.procs.len()];
        let names: HashSet<String> = prog.procs.iter().map(|p| p.name.clone()).chain(self.static_index.keys().cloned()).collect();
        for (i, p) in prog.procs.iter().enumerate() {
            let named = matches!(&p.body, ProcBody::Asm(text) if asm_names_program(text, &names));
            if named && self.out.procs[i].sig.ctx != Ctx::Core {
                self.core_reason[i] = Some("it is an asm procedure".to_string());
            }
            if named && self.out.procs[i].sig.ctx == Ctx::Any {
                self.reach[i] = 1 << REACH_FIRST;
                self.reach_why.insert((i, REACH_FIRST), "it is an asm procedure".to_string());
            }
            if named {
                self.worker_reason[i] = Some("it is an asm procedure".to_string());
            }
            self.check_proc(i, p)?;
        }
        self.check_core_calls()?;
        self.check_worker_calls()?;
        self.check_domain_calls()?;
        self.out.records = self.layouts.iter().map(|l| l.clone().expect("layout")).collect();
        self.out.unions = self.union_layouts.iter().map(|l| l.clone().expect("union layout")).collect();
        match self.proc_index.get("kmain") {
            Some(i) => {
                self.out.entry = Some(*i);
                let sig = &self.out.procs[*i].sig;
                if sig.ctx != Ctx::Boot || sig.params.len() != 1 {
                    return err(&self.out.procs[*i].file, self.out.procs[*i].line, "kmain must take one parameter and run in boot");
                }
            }
            None if require_entry => return Err("no kmain procedure".to_string()),
            None => {}
        }
        Ok(())
    }

    /// Named types come first; their base must be a host-order integer type name or a floating-point type name.
    fn collect_types(&mut self, prog: &Program) -> R<()> {
        for t in &prog.types {
            let builtin = IntKind::from_name(&t.name).is_some()
                || FloatKind::from_name(&t.name).is_some()
                || t.name == "bool"
                || t.name == "str";
            if builtin || self.named_index.contains_key(&t.name) {
                return err(&t.file, t.line, format!("type '{}' is already defined", t.name));
            }
            let base = match &t.base {
                TypeExpr::Name(n) => match (IntKind::from_name(n), FloatKind::from_name(n)) {
                    (Some(k), _) if !k.is_big_endian() => Some(Base::Int(k)),
                    (_, Some(f)) => {
                        if self.no_float {
                            return err(&t.file, t.line, NO_FLOAT);
                        }
                        Some(Base::Float(f))
                    }
                    _ => None,
                },
                _ => None,
            };
            let b = match base {
                Some(b) => b,
                None => return err(&t.file, t.line, "a named type needs an integer or floating-point base type"),
            };
            self.named_index.insert(t.name.clone(), self.out.named.len());
            self.out.named.push((t.name.clone(), b));
        }
        Ok(())
    }

    fn collect_records(&mut self, prog: &Program) -> R<()> {
        let str_record = RecordDecl {
            name: "str".to_string(),
            fields: vec![
                FieldDecl { name: "len".into(), ty: TypeExpr::Name("u64".into()), align: None },
                FieldDecl {
                    name: "bytes".into(),
                    ty: TypeExpr::Array(
                        Box::new(TypeExpr::Name("u8".into())),
                        Box::new(Expr { id: u32::MAX, line: 0, kind: ExprKind::Int(0) }),
                    ),
                    align: None,
                },
            ],
            line: 0,
            file: "<builtin>".into(),
        };
        self.record_decls.push(str_record);
        self.record_index.insert("str".to_string(), STR_RECORD);
        for r in &prog.records {
            let taken = self.record_index.contains_key(&r.name) || self.named_index.contains_key(&r.name);
            if taken || IntKind::from_name(&r.name).is_some() || r.name == "bool" {
                return err(&r.file, r.line, format!("type '{}' is already defined", r.name));
            }
            let mut seen = HashSet::new();
            for f in &r.fields {
                if !seen.insert(f.name.clone()) {
                    return err(&r.file, r.line, format!("duplicate field '{}' in record '{}'", f.name, r.name));
                }
            }
            self.record_index.insert(r.name.clone(), self.record_decls.len());
            self.record_decls.push(r.clone());
        }
        self.layouts = vec![None; self.record_decls.len()];
        Ok(())
    }

    /// Unions share the namespace of type names with records, named types and the built-in types.
    fn collect_unions(&mut self, prog: &Program) -> R<()> {
        for u in &prog.unions {
            let taken = self.record_index.contains_key(&u.name)
                || self.union_index.contains_key(&u.name)
                || self.named_index.contains_key(&u.name);
            if taken || IntKind::from_name(&u.name).is_some() || u.name == "bool" {
                return err(&u.file, u.line, format!("type '{}' is already defined", u.name));
            }
            let mut seen = HashSet::new();
            for (case, _) in &u.cases {
                if !seen.insert(case.clone()) {
                    return err(&u.file, u.line, format!("duplicate case '{}' in union '{}'", case, u.name));
                }
            }
            self.union_index.insert(u.name.clone(), self.union_decls.len());
            self.union_decls.push(u.clone());
        }
        self.union_layouts = vec![None; self.union_decls.len()];
        Ok(())
    }

    fn collect_names(&mut self, prog: &Program) -> R<()> {
        let mut seen: HashMap<String, (String, u32)> = HashMap::new();
        let mut note = |name: &str, file: &str, line: u32| -> R<()> {
            if let Some((f, l)) = seen.get(name) {
                return err(file, line, format!("'{}' is already defined at {}:{}", name, f, l));
            }
            seen.insert(name.to_string(), (file.to_string(), line));
            Ok(())
        };
        let mut domains = HashSet::new();
        for d in &prog.domains {
            if !domains.insert(d.name.as_str()) {
                return err(&d.file, d.line, format!("domain '{}' is already declared", d.name));
            }
        }
        note("handler_stubs", "<builtin>", 0)?;
        note("kernel_end", "<builtin>", 0)?;
        note("sys_services", "<builtin>", 0)?;
        for name in SANDBOX_STATICS {
            note(name, "<builtin>", 0)?;
        }
        for c in &prog.consts {
            note(&c.name, &c.file, c.line)?;
            self.const_decls.insert(c.name.clone(), c.clone());
        }
        // An arena takes two statics, its counter and its elements, at its declaration position; the first arena of a lifetime declares it.
        let mut next_static = 0;
        for s in &prog.statics {
            note(&s.name, &s.file, s.line)?;
            let life = match &s.arena {
                None => {
                    self.static_index.insert(s.name.clone(), next_static);
                    next_static += 1;
                    continue;
                }
                Some(life) => life,
            };
            let l = match self.lifetime_index.get(life) {
                Some(l) => *l,
                None => {
                    note(life, &s.file, s.line)?;
                    let l = self.out.lifetimes.len();
                    self.lifetime_index.insert(life.clone(), l);
                    self.out.lifetimes.push(LifetimeInfo { name: life.clone(), arenas: Vec::new(), roots: Vec::new(), domain: None });
                    l
                }
            };
            let a = self.out.arenas.len();
            self.arena_index.insert(s.name.clone(), a);
            self.out.lifetimes[l].arenas.push(a);
            self.out.arenas.push(ArenaInfo {
                name: s.name.clone(),
                life: l,
                elem: Type::Unit,
                count: 0,
                counter: next_static,
                elems: next_static + 1,
            });
            next_static += 2;
        }
        for (i, p) in prog.procs.iter().enumerate() {
            note(&p.name, &p.file, p.line)?;
            self.proc_index.insert(p.name.clone(), i);
        }
        Ok(())
    }

    /// Rule 9 for records and unions: each holds pointers into at most one lifetime; records are checked before unions.
    fn check_type_lifetimes(&mut self) -> R<()> {
        for i in 1..self.record_decls.len() {
            let lives = self.lifetimes_of(&Type::Record(i));
            if lives.len() > 1 {
                let d = &self.record_decls[i];
                return err(&d.file, d.line, format!("type {} holds pointers into two lifetimes", d.name));
            }
        }
        for i in 0..self.union_decls.len() {
            let lives = self.lifetimes_of(&Type::Union(i));
            if lives.len() > 1 {
                let d = &self.union_decls[i];
                return err(&d.file, d.line, format!("type {} holds pointers into two lifetimes", d.name));
            }
        }
        self.record_life = (0..self.record_decls.len()).map(|i| self.lifetimes_of(&Type::Record(i)).first().copied()).collect();
        self.union_life = (0..self.union_decls.len()).map(|i| self.lifetimes_of(&Type::Union(i)).first().copied()).collect();
        Ok(())
    }

    /// The lifetimes a type holds pointers into, in the order of its fields, cases and elements; pointer targets and procedure types do not count.
    fn lifetimes_of(&self, t: &Type) -> Vec<usize> {
        let mut out = Vec::new();
        self.collect_lifetimes(t, &mut out);
        out
    }

    fn collect_lifetimes(&self, t: &Type, out: &mut Vec<usize>) {
        match t {
            Type::Ptr(Space::Arena(a), _) => {
                let l = self.out.arenas[*a].life;
                if !out.contains(&l) {
                    out.push(l);
                }
            }
            Type::Array(e, _) => self.collect_lifetimes(e, out),
            Type::Record(i) => {
                if let Some(Some(layout)) = self.layouts.get(*i) {
                    for f in &layout.fields {
                        self.collect_lifetimes(&f.ty, out);
                    }
                }
            }
            Type::Union(i) => {
                if let Some(Some(layout)) = self.union_layouts.get(*i) {
                    for t in layout.cases.iter().filter_map(|(_, t)| t.as_ref()) {
                        self.collect_lifetimes(t, out);
                    }
                }
            }
            _ => {}
        }
    }

    /// The one lifetime a type holds pointers into, from the tables rule 9 filled.
    fn life_of(&self, t: &Type) -> Option<usize> {
        match t {
            Type::Ptr(Space::Arena(a), _) => Some(self.out.arenas[*a].life),
            Type::Array(e, _) => self.life_of(e),
            Type::Record(i) => self.record_life.get(*i).copied().flatten(),
            Type::Union(i) => self.union_life.get(*i).copied().flatten(),
            _ => None,
        }
    }

    fn ctx_name(&self, c: Ctx) -> String {
        match c {
            Ctx::Life(l) => self.out.lifetimes[l].name.clone(),
            Ctx::Domain(d) => self.out.domains[d].name.clone(),
            other => other.name().to_string(),
        }
    }

    /// Rule 5: a type that holds pointers into a lifetime is allowed only in procedures of that lifetime and in `any`.
    fn require_life_ctx(&self, t: &Type, ctx: Ctx, line: u32) -> R<()> {
        match self.life_of(t) {
            Some(l) if ctx != Ctx::Any && ctx != Ctx::Life(l) => self.fail(
                line,
                format!("a pointer into lifetime {} cannot be used in context {}", self.out.lifetimes[l].name, self.ctx_name(ctx)),
            ),
            _ => Ok(()),
        }
    }

    /// Resolves the context after `in`: a built-in one or a lifetime.
    fn resolve_ctx(&self, c: &CtxExpr, line: u32) -> R<Ctx> {
        match c {
            CtxExpr::Known(c) => Ok(*c),
            CtxExpr::Named(n) => match (self.lifetime_index.get(n), self.domain_index.get(n)) {
                (Some(l), _) => Ok(Ctx::Life(*l)),
                (None, Some(d)) => Ok(Ctx::Domain(*d)),
                (None, None) => self.fail(line, format!("unknown context '{}'", n)),
            },
        }
    }

    /// Domains (ADR 0069): each name once, at most 63, every name after `after` a domain, the order without a cycle; a lifetime of the same name becomes the domain's.
    fn collect_domains(&mut self, prog: &Program) -> R<()> {
        for d in &prog.domains {
            if self.out.domains.len() == REACH_FIRST as usize {
                return err(&d.file, d.line, "a program has at most 63 domains");
            }
            let i = self.out.domains.len();
            let lock = self.static_index[&domain_static(&d.name)];
            let life = self.lifetime_index.get(&d.name).copied();
            if let Some(l) = life {
                self.out.lifetimes[l].domain = Some(i);
            }
            self.domain_index.insert(d.name.clone(), i);
            self.lock_domain.insert(lock, i);
            self.out.domains.push(DomainInfo { name: d.name.clone(), lock, before: 0, life });
        }
        let mut direct = vec![0u64; prog.domains.len()];
        for (i, d) in prog.domains.iter().enumerate() {
            for a in &d.after {
                match self.domain_index.get(a) {
                    Some(&j) => direct[i] |= 1 << j,
                    None => return err(&d.file, d.line, format!("unknown domain '{}' after after", a)),
                }
            }
        }
        // The domains each may enter: those after `after`, and what they may enter, until nothing changes.
        let mut before = direct.clone();
        loop {
            let mut changed = false;
            for i in 0..before.len() {
                let mut b = before[i];
                for (j, bj) in before.iter().enumerate() {
                    if b & (1 << j) != 0 {
                        b |= *bj;
                    }
                }
                if b != before[i] {
                    before[i] = b;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        for (i, d) in prog.domains.iter().enumerate() {
            if before[i] & (1 << i) != 0 {
                return err(&d.file, d.line, format!("the order of the domains has a cycle through '{}'", d.name));
            }
            self.out.domains[i].before = before[i];
        }
        Ok(())
    }

    /// The domain a context runs in: a domain's own, or a lifetime's that is one.
    fn dom_of(&self, c: Ctx) -> Option<usize> {
        match c {
            Ctx::Domain(d) => Some(d),
            Ctx::Life(l) => self.out.lifetimes[l].domain,
            _ => None,
        }
    }

    /// The context of a domain's code: its lifetime's when it has one.
    fn dom_ctx(&self, d: usize) -> Ctx {
        match self.out.domains[d].life {
            Some(l) => Ctx::Life(l),
            None => Ctx::Domain(d),
        }
    }

    /// Notes a bit of what the any procedure being checked reaches, with the first reason for it.
    fn note_reach(&mut self, bit: u32, why: String) {
        if self.in_proc && self.ctx == Ctx::Any {
            self.reach[self.cur] |= 1 << bit;
            self.reach_why.entry((self.cur, bit)).or_insert(why);
        }
    }

    /// A callee of context `callee` may be called from `caller`: a domain's procedure only in that domain, everything else as before.
    fn callable(&self, callee: Ctx, caller: Ctx) -> bool {
        match self.dom_of(callee) {
            Some(d) => self.dom_of(caller) == Some(d),
            None => Ctx::callable_from(callee, caller),
        }
    }

    fn collect_consts(&mut self, prog: &Program) -> R<()> {
        for c in &prog.consts {
            self.ensure_const(&c.name, c.line)?;
        }
        Ok(())
    }

    fn ensure_const(&mut self, name: &str, use_line: u32) -> R<ConstVal> {
        if let Some(v) = self.const_values.get(name) {
            return Ok(v.clone());
        }
        let decl = match self.const_decls.get(name) {
            Some(d) => d.clone(),
            None => return self.fail(use_line, format!("unknown constant '{}'", name)),
        };
        if !self.const_in_progress.insert(name.to_string()) {
            return err(&decl.file, decl.line, format!("constant '{}' depends on itself", name));
        }
        let saved_file = std::mem::replace(&mut self.file, decl.file.clone());
        let saved_scopes = std::mem::take(&mut self.scopes);
        let saved_params = std::mem::take(&mut self.params);
        let saved_in_proc = std::mem::replace(&mut self.in_proc, false);
        let result = (|| {
            let ty = self.resolve_type(&decl.ty, decl.line)?;
            if !ty.is_value() {
                return self.fail(decl.line, "constants must have a value type");
            }
            if is_guest(&ty) {
                return self.fail(decl.line, GUEST_ONLY_LOCAL);
            }
            if ty == Type::Str {
                if !matches!(decl.value.kind, ExprKind::Str(_) | ExprKind::Embed(_)) {
                    return self.fail(decl.line, "str constants need a string literal or an embed");
                }
                self.check_value(&decl.value, Some(&ty))?;
                return Ok(ConstVal::Str(self.out.blob_refs[&decl.value.id]));
            }
            let vt = self.check_value(&decl.value, Some(&ty))?;
            self.require_compatible(&ty, &vt, decl.line)?;
            match self.out.consts.get(&decl.value.id) {
                Some(v) => Ok(ConstVal::Int(ty, *v)),
                None => self.fail(decl.line, format!("the value of constant '{}' is not a compile-time constant", name)),
            }
        })();
        self.file = saved_file;
        self.scopes = saved_scopes;
        self.params = saved_params;
        self.in_proc = saved_in_proc;
        self.const_in_progress.remove(name);
        let v = result?;
        self.const_values.insert(name.to_string(), v.clone());
        Ok(v)
    }

    fn ensure_layout(&mut self, idx: usize) -> R<()> {
        if self.layouts[idx].is_some() {
            return Ok(());
        }
        let decl = self.record_decls[idx].clone();
        if !self.layout_in_progress.insert(idx) {
            return err(&decl.file, decl.line, format!("record '{}' contains itself", decl.name));
        }
        let saved_file = std::mem::replace(&mut self.file, decl.file.clone());
        let mut fields = Vec::new();
        let mut offset = 0u64;
        let mut result = Ok(());
        for f in &decl.fields {
            let r: R<()> = (|| {
                if let Some(a) = &f.align {
                    let align = self.const_u64(a)?;
                    if align == 0 || !align.is_power_of_two() {
                        return self.fail(decl.line, "align must be a power of two");
                    }
                    offset = offset.div_ceil(align) * align;
                }
                let ty = self.resolve_type(&f.ty, decl.line)?;
                if is_guest(&ty) {
                    return self.fail(decl.line, GUEST_ONLY_LOCAL);
                }
                let size = self.size_of(&ty, decl.line)?;
                fields.push(FieldLayout { name: f.name.clone(), ty, offset });
                offset += size;
                Ok(())
            })();
            if r.is_err() {
                result = r;
                break;
            }
        }
        self.file = saved_file;
        self.layout_in_progress.remove(&idx);
        result?;
        self.layouts[idx] = Some(RecordLayout { name: decl.name.clone(), fields, size: offset });
        Ok(())
    }

    fn layout(&mut self, idx: usize, line: u32) -> R<RecordLayout> {
        self.ensure_layout(idx)?;
        match &self.layouts[idx] {
            Some(l) => Ok(l.clone()),
            None => self.fail(line, "internal error: missing record layout"),
        }
    }

    /// Resolves the payload types of a union; payloads must be value types.
    fn ensure_union(&mut self, idx: usize) -> R<()> {
        if self.union_layouts[idx].is_some() {
            return Ok(());
        }
        let decl = self.union_decls[idx].clone();
        let saved_file = std::mem::replace(&mut self.file, decl.file.clone());
        let result = (|| {
            let mut cases = Vec::new();
            for (name, ty) in &decl.cases {
                let payload = match ty {
                    Some(te) => {
                        let t = self.resolve_type(te, decl.line)?;
                        if !t.is_value() {
                            return self.fail(decl.line, "union payloads must be value types; use a pointer");
                        }
                        if is_guest(&t) {
                            return self.fail(decl.line, GUEST_ONLY_LOCAL);
                        }
                        Some(t)
                    }
                    None => None,
                };
                cases.push((name.clone(), payload));
            }
            Ok(UnionLayout { name: decl.name.clone(), cases, size: Self::union_size(&decl) })
        })();
        self.file = saved_file;
        self.union_layouts[idx] = Some(result?);
        Ok(())
    }

    fn union_layout(&mut self, idx: usize, line: u32) -> R<UnionLayout> {
        self.ensure_union(idx)?;
        match &self.union_layouts[idx] {
            Some(l) => Ok(l.clone()),
            None => self.fail(line, "internal error: missing union layout"),
        }
    }

    /// The tag word, plus a payload word when any case has a payload.
    fn union_size(decl: &UnionDecl) -> u64 {
        if decl.cases.iter().any(|(_, t)| t.is_some()) { 16 } else { 8 }
    }

    fn size_of(&mut self, ty: &Type, line: u32) -> R<u64> {
        Ok(match ty {
            Type::Record(i) => self.layout(*i, line)?.size,
            Type::Union(i) => Self::union_size(&self.union_decls[*i]),
            Type::Array(t, n) => self.size_of(t, line)?.checked_mul(*n).ok_or("array too large")?,
            other => other.size(&[], &[]),
        })
    }

    fn resolve_type(&mut self, t: &TypeExpr, line: u32) -> R<Type> {
        match t {
            TypeExpr::Name(n) => {
                if let Some(k) = IntKind::from_name(n) {
                    return Ok(Type::Int(k));
                }
                if let Some(f) = FloatKind::from_name(n) {
                    if self.no_float {
                        return self.fail(line, NO_FLOAT);
                    }
                    return Ok(Type::Float(f));
                }
                match n.as_str() {
                    "bool" => Ok(Type::Bool),
                    "str" => Ok(Type::Str),
                    _ if self.named_index.contains_key(n) => {
                        let i = self.named_index[n];
                        Ok(Type::Named(i, self.out.named[i].1))
                    }
                    _ => match (self.record_index.get(n), self.union_index.get(n)) {
                        (Some(i), _) => Ok(Type::Record(*i)),
                        (None, Some(i)) => Ok(Type::Union(*i)),
                        (None, None) => self.fail(line, format!("unknown type '{}'", n)),
                    },
                }
            }
            TypeExpr::Ptr(space, inner) => {
                if self.restricted && matches!(space, Space::Port | Space::Mmio | Space::Phys) {
                    return self.fail(line, "port@, mmio@ and phys@ are not allowed in a run program");
                }
                if self.restricted && *space == Space::Guest {
                    return self.fail(line, "guest@ is not allowed in a run program");
                }
                if self.target != Target::X86_64 && *space == Space::Port {
                    return self.fail(line, self.x86_only("port@ is"));
                }
                if self.target != Target::X86_64 && *space == Space::Guest {
                    return self.fail(line, self.x86_only("guest@ is"));
                }
                if self.target == Target::Wasm32 && matches!(space, Space::Mmio | Space::Phys) {
                    return self.fail(line, self.not_on_wasm(&format!("{}@ is", space.name())));
                }
                let target = self.resolve_type(inner, line)?;
                if is_guest(&target) {
                    return self.fail(line, GUEST_ONLY_LOCAL);
                }
                if *space == Space::Port && target.is_big_endian() {
                    return self.fail(line, "port@ cannot hold big-endian types");
                }
                if *space == Space::Port && target.is_float() {
                    return self.fail(line, "port@ cannot hold floating-point types");
                }
                if *space == Space::Mem && target.is_secret() && target.is_big_endian() {
                    return self.fail(line, "secret@ cannot hold big-endian types");
                }
                Ok(Type::Ptr(*space, Box::new(target)))
            }
            TypeExpr::Secret(inner) => {
                let t = self.resolve_type(inner, line)?;
                if !matches!(t.plain(), Type::Int(_) | Type::Bool) || t.is_secret() {
                    return self.fail(line, "secret applies to integer and bool types");
                }
                Ok(Type::Secret(Box::new(t)))
            }
            TypeExpr::Array(elem, n) => {
                let count = self.const_u64(n)?;
                let elem = self.resolve_type(elem, line)?;
                if is_guest(&elem) {
                    return self.fail(line, GUEST_ONLY_LOCAL);
                }
                Ok(Type::Array(Box::new(elem), count))
            }
            TypeExpr::ArenaPtr(name, inner) => {
                let a = match self.arena_index.get(name) {
                    Some(a) => *a,
                    None => return self.fail(line, format!("unknown space '{}'", name)),
                };
                let target = self.resolve_type(inner, line)?;
                if is_guest(&target) {
                    return self.fail(line, GUEST_ONLY_LOCAL);
                }
                Ok(Type::Ptr(Space::Arena(a), Box::new(target)))
            }
            TypeExpr::Proc(params, ret, ctx) => {
                let ctx = self.resolve_ctx(ctx, line)?;
                let mut ps = Vec::new();
                for p in params {
                    ps.push(self.resolve_type(p, line)?);
                }
                let r = match ret {
                    Some(t) => self.resolve_type(t, line)?,
                    None => Type::Unit,
                };
                if is_guest(&r) {
                    return self.fail(line, GUEST_RETURN);
                }
                Ok(Type::Proc(ProcSig { params: ps, ret: Box::new(r), ctx }))
            }
        }
    }

    /// Evaluates an expression that must be a compile-time constant of integer type.
    fn const_u64(&mut self, e: &Expr) -> R<u64> {
        if e.id == u32::MAX {
            if let ExprKind::Int(v) = e.kind {
                return Ok(v);
            }
        }
        let saved_scopes = std::mem::take(&mut self.scopes);
        let saved_params = std::mem::take(&mut self.params);
        let saved_in_proc = std::mem::replace(&mut self.in_proc, false);
        let t = self.check_value(e, Some(&Type::u64()));
        self.scopes = saved_scopes;
        self.params = saved_params;
        self.in_proc = saved_in_proc;
        let t = t?;
        if !t.is_int() {
            return self.fail(e.line, "expected an integer constant");
        }
        match self.out.consts.get(&e.id) {
            Some(v) => Ok(*v),
            None => self.fail(e.line, "expected a compile-time constant"),
        }
    }

    fn collect_statics(&mut self, prog: &Program) -> R<()> {
        for s in &prog.statics {
            self.file = s.file.clone();
            let ty = self.resolve_type(&s.ty, s.line)?;
            if is_guest(&ty) {
                return self.fail(s.line, GUEST_ONLY_LOCAL);
            }
            let size = self.size_of(&ty, s.line)?;
            if s.arena.is_some() {
                self.collect_arena(s, ty, size)?;
                continue;
            }
            let lives = self.lifetimes_of(&ty);
            if lives.len() > 1 {
                return self.fail(s.line, format!("type {} holds pointers into two lifetimes", self.show(&ty)));
            }
            if let (Some(l), Some(_)) = (lives.first(), &s.init) {
                return self.fail(s.line, format!("a root of lifetime {} takes no initializer", self.out.lifetimes[*l].name));
            }
            let init = self.static_init(s, &ty)?;
            if let Some(d) = &s.domain {
                match self.domain_index.get(d) {
                    Some(&d) => {
                        self.static_domain.insert(self.out.statics.len(), d);
                    }
                    None => return self.fail(s.line, format!("unknown domain '{}'", d)),
                }
            }
            if s.core {
                if self.restricted {
                    return self.fail(s.line, "core is not allowed in a run program");
                }
                self.core_statics.insert(self.out.statics.len());
            }
            if s.shared {
                if ty.is_ptr() {
                    return self.fail(s.line, format!("shared static '{}' cannot be a pointer; share what it points to", s.name));
                }
                self.shared_statics.insert(self.out.statics.len());
            }
            if let Some(l) = lives.first() {
                self.root_of.insert(self.out.statics.len(), *l);
                self.out.lifetimes[*l].roots.push(self.out.statics.len());
            }
            self.out.statics.push(StaticInfo { name: s.name.clone(), ty, size, init });
        }
        // The roots of a lifetime that is a domain belong to the domain.
        for (&st, &l) in &self.root_of {
            if let Some(d) = self.out.lifetimes[l].domain {
                self.static_domain.insert(st, d);
            }
        }
        // A guard is a shared u64; the statics it guards are known by now.
        for s in prog.statics.iter().filter(|s| s.guard.is_some()) {
            let g = s.guard.as_ref().expect("guard");
            let me = self.static_index[&s.name];
            match self.static_index.get(g) {
                Some(&l) if self.shared_statics.contains(&l) && *self.out.statics[l].ty.plain() == Type::u64() => {
                    self.guard_of.insert(me, l);
                }
                _ => {
                    self.file = s.file.clone();
                    return self.fail(s.line, format!("static '{}' is guarded by '{}', which must be a shared static of type u64", s.name, g));
                }
            }
        }
        let table = Type::Array(Box::new(Type::u64()), 256);
        self.static_index.insert("handler_stubs".to_string(), self.out.statics.len());
        self.out.statics.push(StaticInfo { name: "handler_stubs".into(), ty: table, size: 2048, init: StaticInit::HandlerTable });
        self.static_index.insert("kernel_end".to_string(), self.out.statics.len());
        self.out.statics.push(StaticInfo { name: "kernel_end".into(), ty: Type::u64(), size: 8, init: StaticInit::KernelEnd });
        self.static_index.insert("sys_services".to_string(), self.out.statics.len());
        self.out.statics.push(StaticInfo { name: "sys_services".into(), ty: Type::u64(), size: 8, init: StaticInit::Zero });
        for name in SANDBOX_STATICS {
            self.static_index.insert(name.to_string(), self.out.statics.len());
            self.out.statics.push(StaticInfo { name: name.into(), ty: Type::u64(), size: 8, init: StaticInit::Zero });
        }
        Ok(())
    }

    /// A plain static is frozen when its type holds only integers, booleans and strings and no code assigns it, takes its address or names it in asm.
    fn collect_frozen(&mut self, prog: &Program) {
        let mut written = HashSet::new();
        for s in &prog.statics {
            if let Some(e) = &s.init {
                note_written_expr(e, &mut written);
            }
        }
        for p in &prog.procs {
            match &p.body {
                ProcBody::Code(body) => body.iter().for_each(|st| note_written_stmt(st, &mut written)),
                ProcBody::Asm(text) => {
                    for w in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
                        written.insert(w.to_string());
                    }
                }
            }
        }
        for s in &prog.statics {
            let Some(&i) = self.static_index.get(&s.name) else { continue };
            if s.arena.is_some() || s.domain.is_some() || s.core || s.shared || s.guard.is_some() || written.contains(&s.name) {
                continue;
            }
            if self.root_of.contains_key(&i) || self.static_domain.contains_key(&i) || !frozen_type(&self.out.statics[i].ty) {
                continue;
            }
            self.frozen.insert(i);
        }
    }

    /// An arena `A : [T; N] in L` becomes the zero statics `A.used` and `A`; N is at least 1, T is not secret and holds pointers into L alone.
    fn collect_arena(&mut self, s: &StaticDecl, ty: Type, size: u64) -> R<()> {
        let a = self.arena_index[&s.name];
        let l = self.out.arenas[a].life;
        let (elem, count) = match &ty {
            Type::Array(elem, n) => ((**elem).clone(), *n),
            _ => return self.fail(s.line, "an arena is declared as: arena name : [T; N] in lifetime"),
        };
        if count == 0 {
            return self.fail(s.line, format!("arena {} needs at least one element", s.name));
        }
        if elem.is_secret() {
            return self.fail(s.line, format!("arena {} cannot hold secret elements", s.name));
        }
        if let Some(m) = self.lifetimes_of(&elem).into_iter().find(|m| *m != l) {
            return self.fail(
                s.line,
                format!(
                    "arena {} of lifetime {} cannot hold pointers into lifetime {}",
                    s.name, self.out.lifetimes[l].name, self.out.lifetimes[m].name
                ),
            );
        }
        let info = &mut self.out.arenas[a];
        info.elem = elem;
        info.count = count;
        self.out.statics.push(StaticInfo { name: format!("{}.used", s.name), ty: Type::u64(), size: 8, init: StaticInit::Zero });
        self.out.statics.push(StaticInfo { name: s.name.clone(), ty, size, init: StaticInit::Zero });
        Ok(())
    }

    fn static_init(&mut self, s: &StaticDecl, ty: &Type) -> R<StaticInit> {
        let e = match &s.init {
            None => return Ok(StaticInit::Zero),
            Some(e) => e,
        };
        match ty {
            Type::Array(elem, n) => {
                let items = match &e.kind {
                    ExprKind::ArrayLit(items) => items,
                    _ => return self.fail(s.line, "array statics are initialized with [a, b, c]"),
                };
                let width = match elem.plain() {
                    Type::Int(k) => k.bytes(),
                    Type::Float(f) => f.bytes(),
                    _ => return self.fail(s.line, "only integer and floating-point arrays can have initializers"),
                };
                if items.len() as u64 > *n {
                    return self.fail(s.line, format!("initializer has {} items, the array holds {}", items.len(), n));
                }
                let mut bytes = Vec::with_capacity((*n * width) as usize);
                for item in items {
                    let t = self.check_value(item, Some(elem))?;
                    self.require_compatible(elem, &t, item.line)?;
                    let v = match self.out.consts.get(&item.id) {
                        Some(v) => *v,
                        None => return self.fail(item.line, "array initializers must be constants"),
                    };
                    bytes.extend_from_slice(&v.to_le_bytes()[..width as usize]);
                }
                bytes.resize((*n * width) as usize, 0);
                Ok(StaticInit::Bytes(bytes))
            }
            Type::Record(_) => self.fail(s.line, "records cannot have initializers"),
            Type::Str => match &e.kind {
                ExprKind::Str(_) | ExprKind::Embed(_) => {
                    self.check_value(e, Some(ty))?;
                    Ok(StaticInit::Blob(self.out.blob_refs[&e.id]))
                }
                _ => self.fail(s.line, "str statics are initialized with a string literal or embed"),
            },
            Type::Proc(_) => match &e.kind {
                ExprKind::Name(n) if self.proc_index.contains_key(n) => {
                    let t = self.check_value(e, Some(ty))?;
                    self.require_compatible(ty, &t, e.line)?;
                    Ok(StaticInit::Proc(self.proc_index[n]))
                }
                _ => self.fail(s.line, "procedure statics are initialized with a procedure name"),
            },
            _ => {
                let want = ty.view();
                let t = self.check_value(e, Some(&want))?;
                self.require_compatible(&want, &t, e.line)?;
                match self.out.consts.get(&e.id) {
                    Some(v) => {
                        let mut bytes = v.to_le_bytes()[..ty.width() as usize].to_vec();
                        if ty.is_big_endian() {
                            bytes.reverse();
                        }
                        Ok(StaticInit::Bytes(bytes))
                    }
                    None => self.fail(e.line, "static initializers must be constants"),
                }
            }
        }
    }

    fn collect_procs(&mut self, prog: &Program) -> R<()> {
        let mut vectors: HashSet<u64> = HashSet::new();
        for p in &prog.procs {
            self.file = p.file.clone();
            let ctx = self.resolve_ctx(&p.ctx, p.line)?;
            if self.restricted && matches!(p.body, ProcBody::Asm(_)) {
                return self.fail(p.line, "asm procedures are not allowed in a run program");
            }
            if self.restricted && p.vector.is_some() {
                return self.fail(p.line, "handlers are not allowed in a run program");
            }
            if self.target != Target::X86_64 && p.vector.is_some() {
                return self.fail(p.line, self.x86_only("handlers are"));
            }
            if self.target == Target::Wasm32 && matches!(p.body, ProcBody::Asm(_)) {
                return self.fail(p.line, self.not_on_wasm("asm procedures are"));
            }
            let mut params = Vec::new();
            let mut names = Vec::new();
            let mut seen = HashSet::new();
            for param in &p.params {
                let t = self.resolve_type(&param.ty, p.line)?;
                if !t.is_value() {
                    return self.fail(p.line, format!("parameter '{}' must have a value type; pass records by pointer", param.name));
                }
                if !seen.insert(param.name.clone()) {
                    return self.fail(p.line, format!("duplicate parameter '{}'", param.name));
                }
                self.require_life_ctx(&t, ctx, p.line)?;
                params.push(t);
                names.push(param.name.clone());
            }
            let ret = match &p.ret {
                Some(t) => {
                    let t = self.resolve_type(t, p.line)?;
                    if !t.is_value() {
                        return self.fail(p.line, "procedures can only return value types");
                    }
                    if is_guest(&t) {
                        return self.fail(p.line, GUEST_RETURN);
                    }
                    self.require_life_ctx(&t, ctx, p.line)?;
                    t
                }
                None => Type::Unit,
            };
            let vector = match &p.vector {
                Some(e) => {
                    let v = self.const_u64(e)?;
                    if v > 255 {
                        return self.fail(p.line, "handler vectors range from 0 to 255");
                    }
                    if !vectors.insert(v) {
                        return self.fail(p.line, format!("vector {} already has a handler", v));
                    }
                    let frame_ptr = params.len() == 1
                        && matches!(&params[0], Type::Ptr(Space::Mem, inner) if matches!(**inner, Type::Record(_)));
                    if !frame_ptr {
                        return self.fail(p.line, "a handler takes exactly one parameter: a pointer to the frame record");
                    }
                    Some(v as u8)
                }
                None => None,
            };
            self.out.procs.push(ProcInfo {
                name: p.name.clone(),
                sig: ProcSig { params, ret: Box::new(ret), ctx },
                vector,
                param_names: names,
                locals: Vec::new(),
                body: p.body.clone(),
                file: p.file.clone(),
                line: p.line,
            });
        }
        Ok(())
    }

    fn check_proc(&mut self, idx: usize, p: &ProcDecl) -> R<()> {
        let stmts = match &p.body {
            ProcBody::Code(s) => s,
            ProcBody::Asm(_) => return Ok(()),
        };
        self.file = p.file.clone();
        let sig = self.out.procs[idx].sig.clone();
        self.params = self.out.procs[idx].param_names.iter().cloned().zip(sig.params.iter().cloned()).collect();
        self.locals.clear();
        self.scopes = vec![HashMap::new()];
        self.ctx = sig.ctx;
        self.cur = idx;
        if self.restricted && sig.ctx == Ctx::Core {
            return self.fail(p.line, "core is not allowed in a run program");
        }
        self.ret = (*sig.ret).clone();
        self.loop_depth = 0;
        self.loop_labels.clear();
        self.held.clear();
        self.guest_state.clear();
        self.for_depth.clear();
        self.guest_skip.clear();
        self.guest_path.clear();
        self.in_proc = true;
        self.check_block(stmts)?;
        self.in_proc = false;
        self.out.procs[idx].locals = std::mem::take(&mut self.locals);
        self.scopes.clear();
        self.params.clear();
        Ok(())
    }

    /// Worker-safety (ADR 0066), worked out like core-safety: an `any` procedure is unsafe when its body is, or when it calls an unsafe procedure; every call from `worker` must reach a safe one.
    fn check_worker_calls(&mut self) -> R<()> {
        if self.worker_pending.is_empty() {
            return Ok(());
        }
        let n = self.worker_reason.len();
        loop {
            let mut changed = false;
            for i in 0..n {
                if self.worker_reason[i].is_some() || self.out.procs[i].sig.ctx != Ctx::Any {
                    continue;
                }
                let bad = self.dom_calls[i].iter().copied().find(|&c| self.out.procs[c].sig.ctx != Ctx::Worker && self.worker_reason[c].is_some());
                if let Some(c) = bad {
                    self.worker_reason[i] = Some(format!("it calls '{}', which is not worker-safe", self.out.procs[c].name));
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        for (callee, file, line) in std::mem::take(&mut self.worker_pending) {
            if let Some(why) = &self.worker_reason[callee] {
                return err(&file, line, format!("cannot call '{}' (context any) from context worker: {}", self.out.procs[callee].name, why));
            }
        }
        Ok(())
    }

    /// Core-safety (ADR 0052): an `any` procedure is unsafe when its body is, or when it calls an unsafe procedure; every call from `core` must reach a safe one.
    fn check_core_calls(&mut self) -> R<()> {
        if self.core_pending.is_empty() {
            return Ok(());
        }
        let n = self.core_reason.len();
        loop {
            let mut changed = false;
            for i in 0..n {
                if self.core_reason[i].is_some() || self.out.procs[i].sig.ctx != Ctx::Any {
                    continue;
                }
                let bad = self.dom_calls[i].iter().copied().find(|&c| self.out.procs[c].sig.ctx != Ctx::Core && self.core_reason[c].is_some());
                if let Some(c) = bad {
                    self.core_reason[i] = Some(format!("it calls '{}', which is not core-safe", self.out.procs[c].name));
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        for (callee, file, line) in std::mem::take(&mut self.core_pending) {
            if let Some(why) = &self.core_reason[callee] {
                return err(&file, line, format!("cannot call '{}' (context any) from context core: {}", self.out.procs[callee].name, why));
            }
        }
        Ok(())
    }

    /// `enter d do ... end` (ADR 0069): not in interrupt handlers, from a domain only into one before it, the body checked in the domain.
    fn check_enter(&mut self, s: &Stmt, lock: &str, take: &Expr, give: &Expr, body: &[Stmt]) -> R<()> {
        let name = lock.strip_prefix("domain ").unwrap_or(lock).to_string();
        let d = match self.domain_index.get(&name) {
            Some(&d) => d,
            None => return self.fail(s.line, format!("unknown domain '{}'", name)),
        };
        if !self.proc_index.contains_key("domain_enter") || !self.proc_index.contains_key("domain_leave") {
            return self.fail(s.line, "enter needs the procedures domain_enter and domain_leave");
        }
        if self.ctx == Ctx::Irq {
            return self.fail(s.line, "enter cannot be used in context irq");
        }
        if let Some(cur) = self.dom_of(self.ctx) {
            let cn = self.out.domains[cur].name.clone();
            if cur == d {
                return self.fail(s.line, format!("domain {} is entered already here", name));
            }
            if self.out.domains[cur].before & (1 << d) == 0 {
                return self.fail(s.line, format!("domain {} cannot enter {}, which does not come before it (domain {} after {})", cn, name, cn, name));
            }
        }
        if self.in_proc && self.ctx == Ctx::Any {
            self.enters[self.cur] |= 1 << d;
            self.reach_why.entry((self.cur, 64 + d as u32)).or_insert_with(|| format!("it enters {}", name));
        }
        let l = self.out.domains[d].lock;
        self.check_expr(take, None)?;
        let outer = self.ctx;
        self.ctx = self.dom_ctx(d);
        self.held.push((l, self.loop_depth));
        self.enter_outer.push(outer);
        let r = self.check_block(body);
        self.enter_outer.pop();
        self.held.pop();
        self.ctx = outer;
        r?;
        self.check_expr(give, None)?;
        Ok(())
    }

    /// Domain-safety (ADR 0069): what an `any` procedure reaches and enters spreads from callee to caller; every call from another context must reach only what that context may.
    fn check_domain_calls(&mut self) -> R<()> {
        if self.domain_pending.is_empty() {
            return Ok(());
        }
        let n = self.reach.len();
        loop {
            let mut changed = false;
            for i in 0..n {
                if self.out.procs[i].sig.ctx != Ctx::Any {
                    continue;
                }
                for k in 0..self.dom_calls[i].len() {
                    let c = self.dom_calls[i][k];
                    if self.out.procs[c].sig.ctx != Ctx::Any {
                        continue;
                    }
                    let (r, en) = (self.reach[i] | self.reach[c], self.enters[i] | self.enters[c]);
                    if r != self.reach[i] || en != self.enters[i] {
                        self.reach[i] = r;
                        self.enters[i] = en;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        for (callee, ctx, file, line) in std::mem::take(&mut self.domain_pending) {
            let name = self.out.procs[callee].name.clone();
            let (reach, enters) = (self.reach[callee], self.enters[callee]);
            match self.dom_of(ctx) {
                Some(d) => {
                    let dn = self.out.domains[d].name.clone();
                    let bad = reach & !(1u64 << d);
                    if bad != 0 {
                        let bit = bad.trailing_zeros();
                        let why = self.reach_reason(callee, bit, &format!("which is not safe in {}", dn));
                        return err(&file, line, format!("cannot call '{}' (context any) from domain {}: {}", name, dn, why));
                    }
                    let bad = enters & !self.out.domains[d].before;
                    if bad != 0 {
                        let bit = bad.trailing_zeros();
                        let en = self.out.domains[bit as usize].name.clone();
                        let why = self.reach_reason(callee, 64 + bit, &format!("which enters {}", en));
                        return err(&file, line, format!("cannot call '{}' (context any) from domain {}: {}, which does not come before {}", name, dn, why, dn));
                    }
                }
                None => {
                    let bad = reach & !(1u64 << REACH_FIRST);
                    if bad != 0 {
                        let bit = bad.trailing_zeros();
                        let dn = self.out.domains[bit as usize].name.clone();
                        let why = self.reach_reason(callee, bit, &format!("which needs domain {}", dn));
                        return err(&file, line, format!("cannot call '{}' (context any) outside domain {}: {}", name, dn, why));
                    }
                    if ctx == Ctx::Irq && enters != 0 {
                        let bit = enters.trailing_zeros();
                        let en = self.out.domains[bit as usize].name.clone();
                        let why = self.reach_reason(callee, 64 + bit, &format!("which enters {}", en));
                        return err(&file, line, format!("cannot call '{}' (context any) from context irq: {}", name, why));
                    }
                }
            }
        }
        Ok(())
    }

    /// The reason a procedure has a bit (64 + d for entering d): its own, else its first call to an any procedure that has the bit.
    fn reach_reason(&self, p: usize, bit: u32, callee_note: &str) -> String {
        if let Some(why) = self.reach_why.get(&(p, bit)) {
            return why.clone();
        }
        let has = |c: usize| if bit >= 64 { self.enters[c] & (1 << (bit - 64)) != 0 } else { self.reach[c] & (1 << bit) != 0 };
        match self.dom_calls[p].iter().copied().find(|&c| self.out.procs[c].sig.ctx == Ctx::Any && has(c)) {
            Some(c) => format!("it calls '{}', {}", self.out.procs[c].name, callee_note),
            None => "it reaches another domain".to_string(),
        }
    }

    fn check_block(&mut self, stmts: &[Stmt]) -> R<()> {
        self.scopes.push(HashMap::new());
        let r = stmts.iter().try_for_each(|s| self.check_stmt(s));
        self.scopes.pop();
        r
    }

    /// True when the index of type `it` is below `n` by its type, as a `for` counter with a constant end, or as `e & C` or `e % C` with a constant small enough.
    fn index_proven(&self, index: &Expr, it: &Type, n: u64) -> bool {
        let unsigned = it.int_kind().is_some_and(|k| !k.signed());
        let max = match it.int_kind() {
            Some(IntKind::U8) => Some(0xFF),
            Some(IntKind::U16) | Some(IntKind::U16Be) => Some(0xFFFF),
            Some(IntKind::U32) | Some(IntKind::U32Be) => Some(0xFFFF_FFFF),
            _ => None,
        };
        if max.is_some_and(|m: u64| m < n) {
            return true;
        }
        match &index.kind {
            ExprKind::Name(_) => match self.out.names.get(&index.id) {
                Some(NameRef::Local(i)) => self.loop_bounds.get(i).is_some_and(|&hi| hi <= n),
                _ => false,
            },
            ExprKind::Binary(BinOp::BitAnd, l, r) => {
                let c = self.out.consts.get(&r.id).or_else(|| self.out.consts.get(&l.id));
                unsigned && c.is_some_and(|&c| c < n)
            }
            ExprKind::Binary(BinOp::Rem, _, r) => unsigned && self.out.consts.get(&r.id).is_some_and(|&c| c > 0 && c <= n),
            _ => false,
        }
    }

    /// The blob with the base name of the file being checked, made the first time it is needed.
    fn file_blob(&mut self) -> usize {
        if let Some(&b) = self.file_blobs.get(&self.file) {
            return b;
        }
        let base = self.file.rsplit('/').next().unwrap_or(&self.file).to_string();
        let idx = self.out.blobs.len();
        self.out.blobs.push(base.into_bytes());
        self.file_blobs.insert(self.file.clone(), idx);
        idx
    }

    fn declare_local(&mut self, name: &str, ty: Type, mutable: bool, line: u32) -> R<usize> {
        let scope = self.scopes.last_mut().expect("scope");
        if scope.contains_key(name) {
            return err(&self.file, line, format!("'{}' is already defined in this block", name));
        }
        self.require_life_ctx(&ty, self.ctx, line)?;
        let idx = self.locals.len();
        self.locals.push(LocalInfo { name: name.to_string(), ty, mutable });
        self.scopes.last_mut().expect("scope").insert(name.to_string(), idx);
        Ok(idx)
    }

    fn check_stmt(&mut self, s: &Stmt) -> R<()> {
        match &s.kind {
            StmtKind::Bind { name, ty, value, mutable } => {
                let declared = match ty {
                    Some(t) => Some(self.resolve_type(t, s.line)?),
                    None => None,
                };
                let final_ty = match (declared, value) {
                    (Some(t), Some(v)) => {
                        if self.union_lit(v).is_some() {
                            return self.misplaced_union_lit(v);
                        }
                        if t.is_big_endian() {
                            return self.fail(s.line, "u16be and u32be are storage types; declare the local as u16 or u32");
                        }
                        if !t.is_value() {
                            return self.fail(s.line, "records and arrays cannot be initialized; declare them without a value");
                        }
                        let vt = self.check_value(v, Some(&t))?;
                        self.require_storable(&t, &vt, v.line)?;
                        t
                    }
                    (Some(t), None) => t,
                    (None, Some(v)) => self.check_value(v, None)?,
                    (None, None) => return self.fail(s.line, "binding needs a type or a value"),
                };
                let guest = is_guest(&final_ty);
                let slot = self.declare_local(name, final_ty, *mutable, s.line)?;
                if guest {
                    self.guest_state.insert((false, slot), GuestState { depth: self.loop_depth, used: Vec::new() });
                }
                self.out.bind_slots.insert(s.id, slot);
                Ok(())
            }
            StmtKind::Assign { target, value, op: Some(op) } => self.check_compound(s, target, value, *op),
            StmtKind::Assign { target, value, op: None } => {
                if let ExprKind::Name(_) = target.kind {
                    self.guest_skip.insert(target.id);
                }
                let tt = self.check_expr(target, None)?;
                self.require_mutable_lvalue(target)?;
                if let (Type::Union(u), Some((lu, case, args))) = (&tt, self.union_lit(value)) {
                    if lu != *u {
                        return self.misplaced_union_lit(value);
                    }
                    if let Some(space) = self.lvalue_space(target) {
                        self.check_access(space, &tt, target.line)?;
                    }
                    self.check_union_lit(value, lu, case, args)?;
                    let frame_payload =
                        matches!(args, Some([a]) if matches!(self.out.types.get(&a.id), Some(Type::Ptr(Space::Frame, _))));
                    if frame_payload && !self.is_local_name(target) {
                        return self.fail(
                            value.line,
                            "a frame@ pointer to a local cannot be stored outside the frame; bind it with = or pass it as an argument",
                        );
                    }
                    return Ok(());
                }
                if !tt.is_value() {
                    return self.fail(s.line, "records and arrays cannot be assigned as a whole");
                }
                if let Some(space) = self.lvalue_space(target) {
                    self.check_access(space, &tt, target.line)?;
                }
                let vt = self.check_value(value, Some(&tt))?;
                if matches!(vt, Type::Ptr(Space::Frame, _)) && !self.is_local_name(target) {
                    return self.fail(value.line, "a frame@ pointer to a local cannot be stored outside the frame; bind it with = or pass it as an argument");
                }
                // A guest@ binding assigned anew starts fresh (ADR 0088); nothing else may hold one.
                if is_guest(&vt) || is_guest(&tt) {
                    match self.out.names.get(&target.id) {
                        Some(NameRef::Local(i)) => {
                            let slot = *i;
                            self.guest_state.insert((false, slot), GuestState { depth: self.loop_depth, used: Vec::new() });
                        }
                        _ => return self.fail(value.line, "a guest@ pointer cannot be stored outside a local; bind it with = or pass it as an argument"),
                    }
                }
                self.require_storable(&tt, &vt, value.line)
            }
            StmtKind::If { arms, otherwise } => {
                for (cond, body) in arms {
                    if let ExprKind::IsBind(subject, case, bound) = &cond.kind {
                        self.check_is_bind(cond, subject, case, bound, body)?;
                        continue;
                    }
                    self.check_condition(cond)?;
                    self.check_block(body)?;
                }
                if let Some(b) = otherwise {
                    self.check_block(b)?;
                }
                Ok(())
            }
            StmtKind::While { cond, body, label } => {
                self.check_loop_label(label, s.line)?;
                self.check_condition(cond)?;
                self.enter_loop(label);
                let r = self.check_block(body);
                self.leave_loop();
                r
            }
            StmtKind::Loop { body, label } => {
                self.check_loop_label(label, s.line)?;
                self.enter_loop(label);
                let r = self.check_block(body);
                self.leave_loop();
                r
            }
            StmtKind::For { name, from, to, inclusive, step, body, label, .. } => {
                self.check_loop_label(label, s.line)?;
                let ft = self.check_value(from, None)?;
                if !ft.is_int() {
                    return self.fail(from.line, "for ranges must be integers");
                }
                if ft.is_secret() {
                    return self.fail(from.line, "secret values cannot bound a loop");
                }
                let tt = self.check_value(to, Some(&ft))?;
                if tt.is_secret() {
                    return self.fail(to.line, "secret values cannot bound a loop");
                }
                self.require_compatible(&ft, &tt, to.line)?;
                if let Some(st) = step {
                    let stt = self.check_value(st, Some(&ft))?;
                    self.require_compatible(&ft, &stt, st.line)?;
                    let signed = ft.int_kind().is_some_and(|k| k.signed());
                    match self.out.consts.get(&st.id) {
                        Some(&v) if v != 0 && !(signed && (v as i64) < 0) => {}
                        _ => return self.fail(st.line, "for step must be a constant above 0"),
                    }
                }
                self.scopes.push(HashMap::new());
                let r = (|| {
                    let counter = self.declare_local(name, ft.clone(), false, s.line)?;
                    let limit = self.declare_local(&format!("{}.limit", name), ft.clone(), true, s.line)?;
                    self.out.for_slots.insert(s.id, (counter, limit));
                    // A counter that never goes below 0 and stops before a constant stays below it in the body, or at it with ..=.
                    let from_ok = !ft.int_kind().is_some_and(|k| k.signed()) || self.out.consts.get(&from.id).is_some_and(|&v| (v as i64) >= 0);
                    match (from_ok, self.out.consts.get(&to.id).copied()) {
                        (true, Some(hi)) if !*inclusive => {
                            self.loop_bounds.insert(counter, hi);
                        }
                        (true, Some(hi)) if hi != u64::MAX => {
                            self.loop_bounds.insert(counter, hi + 1);
                        }
                        _ => {}
                    }
                    self.for_depth.insert(counter, self.loop_depth);
                    self.enter_loop(label);
                    let r = self.check_block(body);
                    self.leave_loop();
                    self.loop_bounds.remove(&counter);
                    self.for_depth.remove(&counter);
                    r
                })();
                self.scopes.pop();
                r
            }
            StmtKind::Break(label) | StmtKind::Continue(label) => {
                // The index of the loop left: the innermost, or the one of that label.
                let target = match label {
                    Some(name) => match self.loop_labels.iter().rposition(|l| l.as_deref() == Some(name.as_str())) {
                        Some(k) => k,
                        None => return self.fail(s.line, format!("unknown loop label '{}'", name)),
                    },
                    None if self.loop_depth == 0 => return self.fail(s.line, "break and continue need an enclosing loop"),
                    None => self.loop_depth - 1,
                };
                if let Some(&(l, depth)) = self.held.last()
                    && depth > target
                {
                    if let Some(&d) = self.lock_domain.get(&l) {
                        return self.fail(s.line, format!("break and continue cannot leave enter {}; the domain would stay taken", self.out.domains[d].name));
                    }
                    return self.fail(s.line, format!("break and continue cannot leave locked {}; the lock would stay taken", self.out.statics[l].name));
                }
                Ok(())
            }
            StmtKind::Return(_) if !self.held.is_empty() => {
                let l = self.held.last().expect("held").0;
                if let Some(&d) = self.lock_domain.get(&l) {
                    return self.fail(s.line, format!("return cannot leave enter {}; the domain would stay taken", self.out.domains[d].name));
                }
                self.fail(s.line, format!("return cannot leave locked {}; the lock would stay taken", self.out.statics[l].name))
            }
            StmtKind::Locked { lock, take, give, body, domain: true } => self.check_enter(s, lock, take, give, body),
            StmtKind::Locked { lock, take, give, body, domain: false } => {
                let l = match self.static_index.get(lock) {
                    Some(&l) if self.shared_statics.contains(&l) && *self.out.statics[l].ty.plain() == Type::u64() => l,
                    _ => return self.fail(s.line, format!("locked needs a shared static of type u64, found '{}'", lock)),
                };
                if self.held.iter().any(|&(h, _)| h == l) {
                    return self.fail(s.line, format!("lock '{}' is already held here", lock));
                }
                if !self.proc_index.contains_key("lock_take") || !self.proc_index.contains_key("lock_give") {
                    return self.fail(s.line, "locked needs the procedures lock_take and lock_give of lib/thread.tmxl");
                }
                self.check_expr(take, None)?;
                self.held.push((l, self.loop_depth));
                let r = self.check_block(body);
                self.held.pop();
                r?;
                self.check_expr(give, None)?;
                Ok(())
            }
            StmtKind::Return(value) => match value {
                Some(v) => {
                    if self.ret == Type::Unit {
                        return self.fail(s.line, "this procedure returns nothing");
                    }
                    let ret = self.ret.clone();
                    let vt = self.check_value(v, Some(&ret))?;
                    if matches!(vt, Type::Ptr(Space::Frame, _)) {
                        return self.fail(v.line, "a frame@ pointer to a local cannot be returned");
                    }
                    self.require_compatible(&ret, &vt, v.line)
                }
                None => {
                    if self.ret != Type::Unit {
                        return self.fail(s.line, "return needs a value here");
                    }
                    Ok(())
                }
            },
            StmtKind::Expr(e) => {
                if !matches!(e.kind, ExprKind::Call(..)) {
                    return self.fail(s.line, "only calls can stand alone as statements");
                }
                self.check_expr(e, None)?;
                Ok(())
            }
            StmtKind::Match { subject, arms, otherwise } => self.check_match(s, subject, arms, otherwise.as_deref()),
        }
    }

    /// A loop's label may not repeat the label of a loop around it.
    fn check_loop_label(&self, label: &Option<String>, line: u32) -> R<()> {
        match label {
            Some(name) if self.loop_labels.iter().any(|l| l.as_deref() == Some(name.as_str())) => {
                self.fail(line, format!("loop label '{}' is already used by an enclosing loop", name))
            }
            _ => Ok(()),
        }
    }

    fn enter_loop(&mut self, label: &Option<String>) {
        self.loop_depth += 1;
        self.loop_labels.push(label.clone());
    }

    fn leave_loop(&mut self) {
        self.loop_depth -= 1;
        self.loop_labels.pop();
    }

    /// `target op= value` (M105): the target follows the rules of `<-`, the operator those of `target op value`, and the place is read and written once.
    fn check_compound(&mut self, s: &Stmt, target: &Expr, value: &Expr, op: BinOp) -> R<()> {
        if let ExprKind::Name(_) = target.kind {
            self.guest_skip.insert(target.id);
        }
        let tt = self.check_expr(target, None)?;
        self.require_mutable_lvalue(target)?;
        if !tt.is_value() {
            return self.fail(s.line, "records and arrays cannot be assigned as a whole");
        }
        if let Some(space) = self.lvalue_space(target) {
            self.check_access(space, &tt, target.line)?;
        }
        let hint = if matches!(op, BinOp::Shl | BinOp::Shr) { None } else { Some(&tt) };
        let vt = self.check_value(value, hint)?;
        let result = self.binary_rule(op, &tt, &vt, s.line)?;
        self.require_storable(&tt, &result, value.line)
    }

    fn check_match(&mut self, s: &Stmt, subject: &Expr, arms: &[MatchArm], otherwise: Option<&[Stmt]>) -> R<()> {
        let t = self.check_expr(subject, None)?;
        if matches!(t.plain(), Type::Int(_) | Type::Bool) {
            return self.check_value_match(s, subject, &t, arms, otherwise);
        }
        let u = self.union_of_subject(subject, &t, "match")?;
        let layout = self.union_layout(u, s.line)?;
        let hidden = self.declare_local(&format!("match.{}", s.id), Type::u64(), false, s.line)?;
        self.out.match_slots.insert(s.id, hidden);
        let mut covered = vec![false; layout.cases.len()];
        for arm in arms {
            let mut first = None;
            for item in &arm.items {
                let case = match item {
                    CaseItem { lo: Expr { kind: ExprKind::Name(n), .. }, hi: None, .. } => n,
                    _ => return self.fail(arm.line, "expected a case name"),
                };
                let k = match layout.cases.iter().position(|(n, _)| n == case) {
                    Some(k) => k,
                    None => return self.fail(arm.line, format!("union '{}' has no case '{}'", layout.name, case)),
                };
                if covered[k] {
                    return self.fail(arm.line, format!("case '{}' is matched twice", case));
                }
                covered[k] = true;
                first.get_or_insert(k);
            }
            let k = first.ok_or("internal error: a case arm without cases")?;
            self.scopes.push(HashMap::new());
            let r = (|| {
                if let Some(b) = &arm.bind {
                    let ty = match &layout.cases[k].1 {
                        Some(t) => t.clone(),
                        None => return self.fail(arm.line, format!("case '{}' has no payload to bind", layout.cases[k].0)),
                    };
                    let slot = self.declare_local(b, ty, false, arm.line)?;
                    self.out.arm_slots.insert(arm.id, slot);
                }
                self.check_block(&arm.body)
            })();
            self.scopes.pop();
            r?;
        }
        match (otherwise, covered.iter().position(|c| !c)) {
            (None, Some(k)) => self.fail(s.line, format!("match does not cover case '{}'", layout.cases[k].0)),
            (Some(_), None) => self.fail(s.line, "else is unreachable: every case is covered"),
            (Some(b), Some(_)) => self.check_block(b),
            (None, None) => Ok(()),
        }
    }

    /// `match` on an integer or a bool (M106): every item a constant of the subject's type or a range of them, no value twice, every value covered unless `else` covers the rest.
    fn check_value_match(&mut self, s: &Stmt, subject: &Expr, t: &Type, arms: &[MatchArm], otherwise: Option<&[Stmt]>) -> R<()> {
        if matches!(subject.kind, ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Deref(..)) {
            if let Some(space) = self.lvalue_space(subject) {
                self.check_access(space, t, subject.line)?;
            }
        }
        if t.is_secret() {
            return self.fail(subject.line, "secret values cannot steer control flow");
        }
        let hidden = self.declare_local(&format!("match.{}", s.id), Type::u64(), false, s.line)?;
        self.out.match_slots.insert(s.id, hidden);
        let (kmin, kmax) = value_keys(t);
        // The items as ranges of keys, which order signed values like unsigned ones, with the line of their arm.
        let mut items: Vec<(u64, u64, u32)> = Vec::new();
        for arm in arms {
            if arm.bind.is_some() {
                return self.fail(arm.line, "a binding needs a union case");
            }
            for item in &arm.items {
                let lo = self.case_value(&item.lo, t)?;
                let (a, b) = match &item.hi {
                    None => (value_key(t, lo), value_key(t, lo)),
                    Some(e) => {
                        let hi = self.case_value(e, t)?;
                        let (a, b) = (value_key(t, lo), value_key(t, hi));
                        if a > b || (a == b && !item.inclusive) {
                            let op = if item.inclusive { "..=" } else { ".." };
                            return self.fail(arm.line, format!("empty range {} {} {}", show_value(t, lo), op, show_value(t, hi)));
                        }
                        let b = if item.inclusive { b } else { b - 1 };
                        // The width of the range, or 0 when it holds every value of the type.
                        let width = if a == kmin && b == kmax { 0 } else { b.wrapping_sub(a).wrapping_add(1) };
                        self.out.case_widths.insert(item.lo.id, width);
                        (a, b)
                    }
                };
                items.push((a, b, arm.line));
            }
            self.check_block(&arm.body)?;
        }
        let mut twice: Option<u64> = None;
        for (i, x) in items.iter().enumerate() {
            for y in &items[i + 1..] {
                let lo = x.0.max(y.0);
                if lo <= x.1.min(y.1) && twice.is_none_or(|d| lo < d) {
                    twice = Some(lo);
                }
            }
        }
        if let Some(d) = twice {
            // The line of the second item in source order that holds the value.
            let line = items.iter().filter(|x| x.0 <= d && d <= x.1).nth(1).map_or(s.line, |x| x.2);
            return self.fail(line, format!("value {} is matched twice", show_value(t, value_unkey(t, d))));
        }
        let covered = |v: u64| items.iter().any(|x| x.0 <= v && v <= x.1);
        let mut missing = if covered(kmin) { None } else { Some(kmin) };
        for x in &items {
            if x.1 < kmax && missing.is_none_or(|m| x.1 + 1 < m) && !covered(x.1 + 1) {
                missing = Some(x.1 + 1);
            }
        }
        match (otherwise, missing) {
            (None, Some(m)) => self.fail(s.line, format!("match does not cover {}", show_value(t, value_unkey(t, m)))),
            (Some(_), None) => self.fail(s.line, "else is unreachable: every value is covered"),
            (Some(b), Some(_)) => self.check_block(b),
            (None, None) => Ok(()),
        }
    }

    /// An item of a value `match`: a compile-time constant of the subject's type.
    fn case_value(&mut self, e: &Expr, t: &Type) -> R<u64> {
        let vt = self.check_value(e, Some(t))?;
        self.require_compatible(t, &vt, e.line)?;
        match self.out.consts.get(&e.id) {
            Some(&v) => Ok(v),
            None => self.fail(e.line, "expected a compile-time constant"),
        }
    }

    /// `if u is Case(x) then`: the case must carry a payload, which `x` holds as an immutable local of the body alone.
    fn check_is_bind(&mut self, cond: &Expr, subject: &Expr, case: &str, bound: &str, body: &[Stmt]) -> R<()> {
        let u = self.union_subject(subject, "is")?;
        let layout = self.union_layout(u, cond.line)?;
        let k = match layout.cases.iter().position(|(n, _)| n == case) {
            Some(k) => k,
            None => return self.fail(cond.line, format!("union '{}' has no case '{}'", layout.name, case)),
        };
        let ty = match &layout.cases[k].1 {
            Some(t) => t.clone(),
            None => return self.fail(cond.line, format!("case '{}' has no payload to bind", case)),
        };
        self.record(cond, Type::Bool);
        self.scopes.push(HashMap::new());
        let r = (|| {
            let slot = self.declare_local(bound, ty, false, cond.line)?;
            self.out.is_slots.insert(cond.id, slot);
            self.check_block(body)
        })();
        self.scopes.pop();
        r
    }

    /// The operand of `match` or `is`: a union place, or a mem@ or frame@ pointer to a union; returns the union.
    fn union_subject(&mut self, e: &Expr, what: &str) -> R<usize> {
        let t = self.check_expr(e, None)?;
        self.union_of_subject(e, &t, what)
    }

    /// The union of a checked `match` or `is` operand of type `t`.
    fn union_of_subject(&mut self, e: &Expr, t: &Type, what: &str) -> R<usize> {
        let t = t.clone();
        let (u, pointer) = match &t {
            Type::Union(u) => (*u, false),
            Type::Ptr(Space::Phys, _) => return self.fail(e.line, "phys@ addresses cannot be dereferenced; map them first"),
            Type::Ptr(Space::Mem | Space::Frame | Space::Arena(_), inner) if matches!(inner.as_ref(), Type::Union(_)) => match inner.as_ref() {
                Type::Union(u) => (*u, true),
                _ => unreachable!(),
            },
            _ if what == "match" => {
                return self.fail(e.line, format!("match needs a union, an integer, a bool or a pointer to a union, found {}", self.show(&t)));
            }
            _ => return self.fail(e.line, format!("{} needs a union or a pointer to one, found {}", what, self.show(&t))),
        };
        if !pointer || matches!(e.kind, ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Deref(..)) {
            if let Some(space) = self.lvalue_space(e) {
                self.check_access(space, &t, e.line)?;
            }
        }
        Ok(u)
    }

    /// The union, case and payload arguments of `U.Case` or `U.Case(e)` where `U` names a union not shadowed by a local, parameter or static.
    fn union_lit<'e>(&self, e: &'e Expr) -> Option<(usize, &'e str, Option<&'e [Expr]>)> {
        let (field, args) = match &e.kind {
            ExprKind::Call(callee, args) => (callee.as_ref(), Some(args.as_slice())),
            _ => (e, None),
        };
        let (base, case) = match &field.kind {
            ExprKind::Field(base, case) => (base, case),
            _ => return None,
        };
        let name = match &base.kind {
            ExprKind::Name(n) => n,
            _ => return None,
        };
        if self.lookup_local_or_param(name).is_some() || self.static_index.contains_key(name) {
            return None;
        }
        self.union_index.get(name).map(|u| (*u, case.as_str(), args))
    }

    /// A union literal anywhere but on the right of `<-` to a place of its union.
    fn misplaced_union_lit<T>(&self, e: &Expr) -> R<T> {
        self.fail(e.line, "a union value can only be assigned to a place of its type")
    }

    /// Checks that the case exists and that a payload of its type is given exactly when the case has one.
    fn check_union_lit(&mut self, e: &Expr, u: usize, case: &str, args: Option<&[Expr]>) -> R<()> {
        let layout = self.union_layout(u, e.line)?;
        let k = match layout.cases.iter().position(|(n, _)| n == case) {
            Some(k) => k,
            None => return self.fail(e.line, format!("union '{}' has no case '{}'", layout.name, case)),
        };
        match (&layout.cases[k].1, args) {
            (Some(t), Some([a])) => {
                let vt = self.check_value(a, Some(t))?;
                self.require_compatible(t, &vt, a.line)?;
            }
            (Some(_), _) => return self.fail(e.line, format!("case '{}' takes a payload", case)),
            (None, Some(_)) => return self.fail(e.line, format!("case '{}' takes no payload", case)),
            (None, None) => {}
        }
        self.record(e, Type::Union(u));
        Ok(())
    }

    fn check_condition(&mut self, cond: &Expr) -> R<()> {
        let t = self.check_value(cond, Some(&Type::Bool))?;
        if t.is_secret() {
            return self.fail(cond.line, "secret values cannot steer control flow");
        }
        if t != Type::Bool {
            return self.fail(cond.line, format!("condition must be bool, found {}", self.show(&t)));
        }
        Ok(())
    }

    fn show(&self, t: &Type) -> String {
        let records: Vec<RecordLayout> = self
            .layouts
            .iter()
            .enumerate()
            .map(|(i, l)| {
                l.clone().unwrap_or_else(|| RecordLayout { name: self.record_decls[i].name.clone(), fields: vec![], size: 0 })
            })
            .collect();
        let unions: Vec<UnionLayout> =
            self.union_decls.iter().map(|d| UnionLayout { name: d.name.clone(), cases: vec![], size: 0 }).collect();
        let arenas: Vec<String> = self.out.arenas.iter().map(|a| a.name.clone()).collect();
        let lifetimes: Vec<String> = self.out.lifetimes.iter().map(|l| l.name.clone()).collect();
        let domains: Vec<String> = self.out.domains.iter().map(|d| d.name.clone()).collect();
        t.display_with(&records, &unions, &self.out.named, &arenas, &lifetimes, &domains)
    }

    fn compatible(&self, want: &Type, got: &Type) -> bool {
        if want == got {
            return true;
        }
        match (want, got) {
            (Type::Proc(w), Type::Proc(g)) => {
                w.params == g.params && w.ret == g.ret && ((g.ctx == Ctx::Any && self.dom_of(w.ctx).is_none()) || g.ctx == w.ctx)
            }
            (Type::Secret(w), g) => **w == *g,
            _ => false,
        }
    }

    /// Like `require_compatible`, but a secret value may go into a plain place; such stores are counted.
    fn require_storable(&mut self, want: &Type, got: &Type, line: u32) -> R<()> {
        if !want.is_secret() && got.is_secret() && self.compatible(want, got.unlabeled()) {
            self.out.secret_stores += 1;
            return Ok(());
        }
        self.require_compatible(want, got, line)
    }

    fn require_compatible(&self, want: &Type, got: &Type, line: u32) -> R<()> {
        if self.compatible(want, got) {
            Ok(())
        } else {
            self.fail(line, format!("expected {}, found {}", self.show(want), self.show(got)))
        }
    }

    fn check_access(&self, space: Space, ty: &Type, line: u32) -> R<()> {
        match space {
            Space::Phys => self.fail(line, "phys@ addresses cannot be dereferenced; map them first"),
            Space::Guest => self.fail(line, GUEST_DEREF),
            Space::Port => match ty.plain() {
                Type::Int(k) if k.bytes() <= 4 && !k.signed() => Ok(()),
                _ => self.fail(line, format!("port@ accesses must be u8, u16 or u32, found {}", self.show(ty))),
            },
            Space::Mem | Space::Mmio | Space::Frame | Space::Arena(_) => Ok(()),
        }
    }

    /// Space of an lvalue expression, or None if the expression is not an lvalue.
    fn lvalue_space(&self, e: &Expr) -> Option<Space> {
        match &e.kind {
            ExprKind::Name(_) => match self.out.names.get(&e.id) {
                Some(NameRef::Local(_)) | Some(NameRef::Param(_)) => Some(Space::Frame),
                Some(NameRef::Static(_)) => Some(Space::Mem),
                Some(NameRef::Arena(a)) => Some(Space::Arena(*a)),
                _ => None,
            },
            ExprKind::Field(base, _) => match self.out.types.get(&base.id) {
                Some(Type::Record(_)) => self.lvalue_space(base),
                Some(Type::Ptr(s, _)) => Some(*s),
                Some(Type::Str) => Some(Space::Mem),
                _ => None,
            },
            ExprKind::Index(base, _) => match self.out.types.get(&base.id) {
                Some(Type::Array(..)) => self.lvalue_space(base),
                Some(Type::Ptr(s, _)) => Some(*s),
                _ => None,
            },
            ExprKind::Deref(p) => match self.out.types.get(&p.id) {
                Some(Type::Ptr(s, _)) => Some(*s),
                _ => None,
            },
            _ => None,
        }
    }

    /// The byte offset of a place from the 8-byte boundary that statics, locals and pointer targets start on; `None` when an index decides it.
    fn word_offset(&mut self, e: &Expr) -> Option<u64> {
        match &e.kind {
            ExprKind::Name(_) | ExprKind::Deref(_) => Some(0),
            ExprKind::Field(base, field) => {
                let (rec, start) = match self.out.types.get(&base.id)? {
                    Type::Record(i) => (*i, self.word_offset(base)?),
                    Type::Ptr(_, inner) => match inner.as_ref() {
                        Type::Record(i) => (*i, 0),
                        _ => return None,
                    },
                    Type::Str => (STR_RECORD, 0),
                    _ => return None,
                };
                let layout = self.layouts.get(rec)?.as_ref()?;
                layout.fields.iter().find(|f| f.name == *field).map(|f| start + f.offset)
            }
            ExprKind::Index(base, index) => {
                let (elem, start) = match self.out.types.get(&base.id)? {
                    Type::Ptr(_, inner) => ((**inner).clone(), 0),
                    Type::Array(inner, _) => ((**inner).clone(), self.word_offset(base)?),
                    _ => return None,
                };
                let size = self.size_of(&elem, e.line).ok()?;
                match self.out.consts.get(&index.id) {
                    Some(i) => Some(start + i.wrapping_mul(size)),
                    None if size % 8 == 0 => Some(start),
                    None => None,
                }
            }
            _ => None,
        }
    }

    /// The declared type behind a place, which keeps big-endian storage types.
    fn storage_type(&self, e: &Expr) -> Option<Type> {
        match &e.kind {
            ExprKind::Name(_) => match self.out.names.get(&e.id) {
                Some(NameRef::Static(i)) => Some(self.out.statics[*i].ty.clone()),
                _ => None,
            },
            ExprKind::Field(base, field) => {
                let rec = match self.out.types.get(&base.id)? {
                    Type::Record(i) => *i,
                    Type::Ptr(_, inner) => match inner.as_ref() {
                        Type::Record(i) => *i,
                        _ => return None,
                    },
                    Type::Str => STR_RECORD,
                    _ => return None,
                };
                let layout = self.layouts.get(rec)?.as_ref()?;
                layout.fields.iter().find(|f| f.name == *field).map(|f| f.ty.clone())
            }
            ExprKind::Index(base, _) => match self.out.types.get(&base.id)? {
                Type::Ptr(_, inner) | Type::Array(inner, _) => Some((**inner).clone()),
                _ => None,
            },
            ExprKind::Deref(p) => match self.out.types.get(&p.id)? {
                Type::Ptr(_, inner) => Some((**inner).clone()),
                _ => None,
            },
            _ => None,
        }
    }

    fn require_mutable_lvalue(&self, e: &Expr) -> R<()> {
        match &e.kind {
            ExprKind::Name(n) => match self.out.names.get(&e.id) {
                Some(NameRef::Local(i)) => {
                    if self.locals[*i].mutable {
                        Ok(())
                    } else {
                        self.fail(e.line, format!("'{}' was bound with '=' and cannot change; declare it with var", n))
                    }
                }
                Some(NameRef::Param(_)) => self.fail(e.line, format!("parameter '{}' cannot be assigned", n)),
                Some(NameRef::Static(_)) => Ok(()),
                _ => self.fail(e.line, format!("'{}' is not assignable", n)),
            },
            ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Deref(..) => {
                if self.lvalue_space(e).is_some() {
                    Ok(())
                } else {
                    self.fail(e.line, "not an assignable place")
                }
            }
            _ => self.fail(e.line, "not an assignable place"),
        }
    }

    fn check_value(&mut self, e: &Expr, expected: Option<&Type>) -> R<Type> {
        let t = self.check_expr(e, expected)?;
        if !t.is_value() {
            return self.fail(e.line, format!("a value is needed here, found {}", self.show(&t)));
        }
        if matches!(e.kind, ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Deref(..)) {
            if let Some(space) = self.lvalue_space(e) {
                self.check_access(space, &t, e.line)?;
            }
        }
        Ok(t)
    }

    fn record(&mut self, e: &Expr, t: Type) -> Type {
        self.out.types.insert(e.id, t.clone());
        t
    }

    fn fold(&mut self, e: &Expr, v: u64) {
        self.out.consts.insert(e.id, v);
    }

    fn is_literal(e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Float(_) => true,
            ExprKind::Unary(UnOp::Neg | UnOp::BitNot, inner) => Self::is_literal(inner),
            _ => false,
        }
    }

    /// Checks an expression; inside a procedure its type must also pass rule 5.
    fn check_expr(&mut self, e: &Expr, expected: Option<&Type>) -> R<Type> {
        let t = self.check_expr_kind(e, expected)?;
        if self.in_proc {
            self.require_life_ctx(&t, self.ctx, e.line)?;
        }
        Ok(t)
    }

    fn check_expr_kind(&mut self, e: &Expr, expected: Option<&Type>) -> R<Type> {
        match &e.kind {
            ExprKind::Float(lit) => {
                if self.no_float {
                    return self.fail(e.line, NO_FLOAT);
                }
                let t = match expected.map(Type::unlabeled) {
                    Some(t) if t.is_float() => t.clone(),
                    _ => Type::Float(FloatKind::F64),
                };
                let bits = match t.float_kind() {
                    Some(FloatKind::F32) => lit.b32.map(|b| b as u64),
                    _ => lit.b64,
                };
                match bits {
                    Some(b) => self.fold(e, b),
                    None => {
                        let name = t.float_kind().map(FloatKind::name).unwrap_or("f64");
                        return self.fail(e.line, format!("literal does not fit {}", name));
                    }
                }
                Ok(self.record(e, t))
            }
            ExprKind::Int(v) => {
                let t = match expected.map(Type::unlabeled) {
                    Some(t) if t.is_float() => {
                        let bits = match t.float_kind() {
                            Some(FloatKind::F32) => (*v as f32).to_bits() as u64,
                            _ => (*v as f64).to_bits(),
                        };
                        self.fold(e, bits);
                        t.clone()
                    }
                    Some(t @ (Type::Int(_) | Type::Named(..))) => {
                        let k = t.int_kind().ok_or("internal error: literal of no integer kind")?;
                        if !k.fits_literal(*v) {
                            return self.fail(e.line, format!("literal {} does not fit {}", v, k.name()));
                        }
                        self.fold(e, k.normalize(*v));
                        t.clone()
                    }
                    Some(t @ Type::Ptr(..)) => {
                        if *v != 0 && self.restricted {
                            return self.fail(e.line, "integer literals cannot become pointers in a run program");
                        }
                        if *v != 0 && self.in_proc {
                            return self.fail(
                                e.line,
                                "integer literals become pointers only in static and constant initializers; use trust",
                            );
                        }
                        self.fold(e, *v);
                        t.clone()
                    }
                    _ => {
                        self.fold(e, *v);
                        Type::u64()
                    }
                };
                Ok(self.record(e, t))
            }
            ExprKind::Bool(b) => {
                self.fold(e, *b as u64);
                Ok(self.record(e, Type::Bool))
            }
            ExprKind::Str(bytes) => {
                let idx = self.out.blobs.len();
                self.out.blobs.push(bytes.clone());
                self.out.blob_refs.insert(e.id, idx);
                Ok(self.record(e, Type::Str))
            }
            ExprKind::Embed(path) => {
                let full = Path::new(&self.file).parent().unwrap_or(Path::new(".")).join(path);
                let bytes = match std::fs::read(&full) {
                    Ok(b) => b,
                    Err(err) => return self.fail(e.line, format!("cannot embed {}: {}", full.display(), err)),
                };
                let idx = self.out.blobs.len();
                self.out.blobs.push(bytes);
                self.out.blob_refs.insert(e.id, idx);
                Ok(self.record(e, Type::Str))
            }
            ExprKind::Name(n) => {
                if let Some(i) = self.scopes.iter().rev().find_map(|scope| scope.get(n).copied()) {
                    self.out.names.insert(e.id, NameRef::Local(i));
                    let t = self.locals[i].ty.clone();
                    if is_guest(&t) && !self.guest_skip.contains(&e.id) {
                        self.guest_use((false, i), n, Vec::new(), &[], e.line)?;
                    }
                    return Ok(self.record(e, t));
                }
                if let Some(i) = self.params.iter().position(|(p, _)| p == n) {
                    self.out.names.insert(e.id, NameRef::Param(i));
                    let t = self.params[i].1.clone();
                    if is_guest(&t) && !self.guest_skip.contains(&e.id) {
                        self.guest_use((true, i), n, Vec::new(), &[], e.line)?;
                    }
                    return Ok(self.record(e, t));
                }
                if self.const_decls.contains_key(n) {
                    self.out.names.insert(e.id, NameRef::Const);
                    match self.ensure_const(n, e.line)? {
                        ConstVal::Int(t, v) => {
                            self.fold(e, v);
                            return Ok(self.record(e, t));
                        }
                        ConstVal::Str(idx) => {
                            self.out.blob_refs.insert(e.id, idx);
                            return Ok(self.record(e, Type::Str));
                        }
                    }
                }
                if let Some(i) = self.static_index.get(n).copied() {
                    let i = &i;
                    if self.restricted
                        && matches!(n.as_str(), "handler_stubs" | "kernel_end" | "sys_services" | "sys_low" | "sys_high" | "sys_trap" | "sys_call" | "sys_index")
                    {
                        return self.fail(e.line, "the built-in statics are not available in a run program");
                    }
                    if !self.in_proc {
                        return self.fail(e.line, format!("static '{}' cannot be used in a constant", n));
                    }
                    if let Some(l) = self.root_of.get(i).copied()
                        && self.ctx != Ctx::Life(l)
                    {
                        let life = &self.out.lifetimes[l].name;
                        return self.fail(
                            e.line,
                            format!("static {} holds pointers into lifetime {} and can only be used in context {}", n, life, life),
                        );
                    }
                    // A shared static is reached through atomics only, which any core may use (ADR 0069).
                    let frozen = self.frozen.contains(i);
                    if !self.core_statics.contains(i) && !self.shared_statics.contains(i) && !frozen {
                        if self.ctx == Ctx::Core {
                            return self.fail(e.line, format!("static '{}' is not in core and cannot be used in context core", n));
                        }
                        // Code inside enter is the domain's and safe on every core and thread.
                        if self.in_proc && self.enter_outer.is_empty() && self.core_reason[self.cur].is_none() {
                            self.core_reason[self.cur] = Some(format!("it uses the static '{}'", n));
                        }
                    }
                    let shared = self.shared_statics.contains(i);
                    if shared && !self.addr_roots.contains(&e.id) {
                        return self.fail(e.line, format!("shared static '{}' is used only through its address, as in atomic.add(&{}, 1)", n, n));
                    }
                    let guard = self.guard_of.get(i).copied();
                    if let Some(l) = guard
                        && !self.held.iter().any(|&(h, _)| h == l)
                    {
                        let lock = &self.out.statics[l].name;
                        return self.fail(e.line, format!("static '{}' is guarded by '{}' and can only be used inside locked {}", n, lock, lock));
                    }
                    if !shared && guard.is_none() && !frozen {
                        if self.ctx == Ctx::Worker {
                            return self.fail(e.line, format!("static '{}' is neither shared nor guarded and cannot be used in context worker", n));
                        }
                        if self.in_proc && self.enter_outer.is_empty() && self.worker_reason[self.cur].is_none() {
                            self.worker_reason[self.cur] = Some(format!("it uses the static '{}'", n));
                        }
                    }
                    let cur = self.dom_of(self.ctx);
                    match self.static_domain.get(i).copied() {
                        Some(d) if cur == Some(d) => {}
                        Some(d) if self.ctx == Ctx::Any => self.note_reach(d as u32, format!("it uses the static '{}'", n)),
                        Some(d) => {
                            let dn = &self.out.domains[d].name;
                            return self.fail(e.line, format!("static '{}' is in domain {} and can only be used there; enter {} first", n, dn, dn));
                        }
                        None if shared || guard.is_some() || frozen => {}
                        None => match cur {
                            Some(d) => {
                                return self.fail(e.line, format!("static '{}' is not in domain {} and cannot be used there", n, self.out.domains[d].name));
                            }
                            None => self.note_reach(REACH_FIRST, format!("it uses the static '{}'", n)),
                        },
                    }
                    self.out.names.insert(e.id, NameRef::Static(*i));
                    let t = self.out.statics[*i].ty.view();
                    return Ok(self.record(e, t));
                }
                if let Some(i) = self.proc_index.get(n) {
                    self.out.names.insert(e.id, NameRef::Proc(*i));
                    let t = Type::Proc(self.out.procs[*i].sig.clone());
                    return Ok(self.record(e, t));
                }
                if self.arena_index.contains_key(n) {
                    return self.fail(e.line, format!("arena {} cannot be used as a value", n));
                }
                self.fail(e.line, format!("unknown name '{}'", n))
            }
            ExprKind::Field(base, field) => {
                if self.union_lit(e).is_some() {
                    return self.misplaced_union_lit(e);
                }
                let bt = self.check_expr(base, None)?;
                let rec = match &bt {
                    Type::Record(i) => *i,
                    Type::Union(_) => return self.fail(e.line, "payloads are read with match"),
                    Type::Ptr(Space::Phys, _) => return self.fail(e.line, "phys@ addresses cannot be dereferenced; map them first"),
                    Type::Ptr(Space::Guest, _) if !self.guest_path.contains(&e.id) => return self.fail(e.line, GUEST_DEREF),
                    Type::Ptr(_, inner) => match inner.as_ref() {
                        Type::Record(i) => *i,
                        Type::Union(_) => return self.fail(e.line, "payloads are read with match"),
                        other => return self.fail(e.line, format!("{} has no fields", self.show(other))),
                    },
                    Type::Str => STR_RECORD,
                    other => return self.fail(e.line, format!("{} has no fields", self.show(other))),
                };
                let layout = self.layout(rec, e.line)?;
                match layout.fields.iter().find(|f| f.name == *field) {
                    Some(f) => {
                        let t = f.ty.view();
                        Ok(self.record(e, t))
                    }
                    None => self.fail(e.line, format!("record '{}' has no field '{}'", layout.name, field)),
                }
            }
            ExprKind::Index(base, index) => {
                let bt = match self.arena_base(base) {
                    Some(a) => {
                        self.require_arena_ctx(a, e.line)?;
                        self.out.names.insert(base.id, NameRef::Arena(a));
                        let info = &self.out.arenas[a];
                        let t = Type::Array(Box::new(info.elem.clone()), info.count);
                        self.record(base, t)
                    }
                    None => self.check_expr(base, None)?,
                };
                let it = self.check_value(index, None)?;
                if !it.is_int() {
                    return self.fail(index.line, "index must be an integer");
                }
                if it.is_secret() {
                    return self.fail(index.line, "secret values cannot index memory");
                }
                let elem = match &bt {
                    Type::Ptr(Space::Phys, _) => return self.fail(e.line, "phys@ addresses cannot be dereferenced; map them first"),
                    Type::Ptr(Space::Guest, _) if !self.guest_path.contains(&e.id) => return self.fail(e.line, GUEST_DEREF),
                    Type::Ptr(_, inner) => inner.view(),
                    Type::Array(inner, _) => inner.view(),
                    Type::Str => return self.fail(e.line, "index the bytes of a str with s.bytes[i]"),
                    other => return self.fail(e.line, format!("{} cannot be indexed", self.show(other))),
                };
                // A zero-length array such as the bytes of a str is followed by its data and has no bound.
                if let (Type::Array(_, n), Some(&v)) = (&bt, self.out.consts.get(&index.id))
                    && *n > 0
                    && v >= *n
                {
                    let shown = if it.int_kind().is_some_and(|k| k.signed()) { (v as i64).to_string() } else { v.to_string() };
                    return self.fail(index.line, format!("index {} is out of range for {}", shown, self.show(&bt)));
                }
                if let Type::Array(_, n) = &bt
                    && *n > 0
                    && !self.out.consts.contains_key(&index.id)
                {
                    if self.index_proven(index, &it, *n) {
                        self.out.index_proven += 1;
                    } else {
                        let blob = self.file_blob();
                        self.out.index_checks.insert(e.id, (blob, index.line, false));
                    }
                }
                Ok(self.record(e, elem))
            }
            ExprKind::Deref(p) => {
                let pt = self.check_value(p, None)?;
                match pt {
                    Type::Ptr(Space::Phys, _) => self.fail(e.line, "phys@ addresses cannot be dereferenced; map them first"),
                    Type::Ptr(Space::Guest, _) => self.fail(e.line, GUEST_DEREF),
                    Type::Ptr(_, inner) => {
                        let t = inner.view();
                        Ok(self.record(e, t))
                    }
                    other => self.fail(e.line, format!("{} cannot be dereferenced", self.show(&other))),
                }
            }
            ExprKind::AddrOf(inner) => {
                let mut root = inner.as_ref();
                while let ExprKind::Field(b, _) | ExprKind::Index(b, _) = &root.kind {
                    self.guest_path.insert(root.id);
                    root = b;
                }
                if let ExprKind::Name(_) = root.kind {
                    self.addr_roots.insert(root.id);
                    self.guest_skip.insert(root.id);
                }
                let t = self.check_expr(inner, None)?;
                if is_guest(&t) {
                    return self.fail(e.line, "the address of a guest@ pointer cannot be taken");
                }
                self.guest_addr(inner, root)?;
                // The address just past the last element is a place too, as the end of a range.
                if let ExprKind::Index(..) = inner.kind
                    && let Some(check) = self.out.index_checks.get_mut(&inner.id)
                {
                    check.2 = true;
                }
                let t = self.storage_type(inner).unwrap_or(t);
                match self.lvalue_space(inner) {
                    Some(space) => {
                        let pt = Type::Ptr(space, Box::new(t));
                        Ok(self.record(e, pt))
                    }
                    None => self.fail(e.line, "& needs a place: a local, a static, a field, an element or a dereference"),
                }
            }
            ExprKind::Unary(op, inner) => {
                let t = match op {
                    UnOp::Not => {
                        let t = self.check_value(inner, Some(&Type::Bool))?;
                        if *t.plain() != Type::Bool {
                            return self.fail(e.line, "not needs a bool");
                        }
                        if let Some(v) = self.out.consts.get(&inner.id) {
                            let v = (*v == 0) as u64;
                            self.fold(e, v);
                        }
                        t
                    }
                    UnOp::Neg | UnOp::BitNot => {
                        let t = self.check_value(inner, expected.filter(|t| t.is_number()))?;
                        if let (UnOp::Neg, Some(f)) = (op, t.float_kind()) {
                            if let Some(v) = self.out.consts.get(&inner.id).copied() {
                                self.fold(e, v ^ float_sign(f));
                            }
                            return Ok(self.record(e, t));
                        }
                        let k = match t.int_kind() {
                            Some(k) => k,
                            None => return self.fail(e.line, "unary operator needs an integer"),
                        };
                        if let Some(v) = self.out.consts.get(&inner.id).copied() {
                            let r = if *op == UnOp::Neg { v.wrapping_neg() } else { !v };
                            self.fold(e, k.normalize(r));
                        }
                        t
                    }
                };
                Ok(self.record(e, t))
            }
            ExprKind::Binary(op, l, r) => {
                let t = self.check_binary(e, *op, l, r, expected)?;
                Ok(self.record(e, t))
            }
            ExprKind::Cast(inner, ty) => {
                let target = self.resolve_type(ty, e.line)?;
                let st = self.check_value(inner, None)?;
                if !target.is_int() && !target.is_float() {
                    return self.fail(e.line, "as only converts to integer and floating-point types; use trust for pointers");
                }
                if !st.is_int() && !st.is_float() && *st.plain() != Type::Bool {
                    return self.fail(e.line, format!("cannot convert {} with as", self.show(&st)));
                }
                if target.is_float() && *st.plain() == Type::Bool {
                    return self.fail(e.line, format!("cannot convert {} to {} with as", self.show(&st), self.show(&target)));
                }
                if target.is_float() && st.is_secret() {
                    return self.fail(e.line, "a secret value cannot become floating point");
                }
                if let Some(v) = self.out.consts.get(&inner.id).copied() {
                    self.fold(e, convert_const(v, &st, &target));
                }
                let t = Type::labeled(target, st.is_secret());
                Ok(self.record(e, t))
            }
            ExprKind::Trust(ty, inner) => {
                if self.restricted {
                    return self.fail(e.line, "trust is not allowed in a run program");
                }
                let target = self.resolve_type(ty, e.line)?;
                // A procedure value keeps its signature and takes another context (ADR 0069).
                if let Type::Proc(want) = &target {
                    let got = self.check_value(inner, None)?;
                    match &got {
                        Type::Proc(have) if have.params == want.params && have.ret == want.ret => {}
                        _ => return self.fail(e.line, format!("trust converts a procedure value only to the same signature, not {}", self.show(&got))),
                    }
                    self.out.trust_count += 1;
                    return Ok(self.record(e, target));
                }
                if !matches!(target, Type::Ptr(..) | Type::Int(_) | Type::Named(..)) || target.is_float() {
                    return self.fail(e.line, "trust converts to pointer or integer types");
                }
                let st = self.check_value(inner, None)?;
                if !(st.is_int() || st.is_ptr()) {
                    return self.fail(e.line, format!("trust cannot convert {}", self.show(&st)));
                }
                let device = |t: &Type| matches!(t, Type::Ptr(Space::Phys | Space::Mmio | Space::Port, _));
                let arena = |t: &Type| matches!(t, Type::Ptr(Space::Arena(_), _));
                if (arena(&target) && device(&st)) || (device(&target) && arena(&st)) {
                    return self.fail(e.line, "trust cannot convert between an arena pointer and phys@, mmio@ or port@");
                }
                self.out.trust_count += 1;
                if st.is_secret() {
                    self.out.declassify_count += 1;
                }
                if let Some(v) = self.out.consts.get(&inner.id).copied() {
                    let v = match target.int_kind() {
                        Some(k) => k.normalize(v),
                        None => v,
                    };
                    self.fold(e, v);
                }
                Ok(self.record(e, target))
            }
            ExprKind::Call(callee, args) => {
                if self.union_lit(e).is_some() {
                    return self.misplaced_union_lit(e);
                }
                let t = self.check_call(e, callee, args)?;
                Ok(self.record(e, t))
            }
            ExprKind::Is(inner, case) => {
                let u = self.union_subject(inner, "is")?;
                let layout = self.union_layout(u, e.line)?;
                if !layout.cases.iter().any(|(n, _)| n == case) {
                    return self.fail(e.line, format!("union '{}' has no case '{}'", layout.name, case));
                }
                Ok(self.record(e, Type::Bool))
            }
            ExprKind::IsBind(..) => self.fail(e.line, "a binding on is is only allowed as the condition of if or elif"),
            ExprKind::Sizeof(ty) => {
                let t = self.resolve_type(ty, e.line)?;
                let size = self.size_of(&t, e.line)?;
                self.fold(e, size);
                Ok(self.record(e, Type::u64()))
            }
            ExprKind::ArrayLit(_) => self.fail(e.line, "array literals are only allowed as static initializers"),
        }
    }

    fn check_binary(&mut self, e: &Expr, op: BinOp, l: &Expr, r: &Expr, expected: Option<&Type>) -> R<Type> {
        if op.is_logical() {
            let lt = self.check_value(l, Some(&Type::Bool))?;
            let rt = self.check_value(r, Some(&Type::Bool))?;
            if *lt.plain() != Type::Bool || *rt.plain() != Type::Bool {
                return self.fail(e.line, format!("{} needs bool operands", op.symbol()));
            }
            if lt.is_secret() || rt.is_secret() {
                return self.fail(e.line, "secret values cannot steer control flow");
            }
            if let (Some(a), Some(b)) = (self.out.consts.get(&l.id).copied(), self.out.consts.get(&r.id).copied()) {
                let v = if op == BinOp::And { (a != 0 && b != 0) as u64 } else { (a != 0 || b != 0) as u64 };
                self.fold(e, v);
            }
            return Ok(Type::Bool);
        }
        if op.is_comparison() {
            for side in [l, r] {
                if let ExprKind::Name(_) = side.kind {
                    self.guest_skip.insert(side.id);
                }
            }
        }
        let is_shift = matches!(op, BinOp::Shl | BinOp::Shr);
        let hint = if op.is_comparison() { None } else { expected.filter(|t| t.is_number()) };
        let (lt, rt) = if is_shift {
            let lt = self.check_value(l, hint)?;
            let rt = self.check_value(r, None)?;
            (lt, rt)
        } else if Self::is_literal(l) && !Self::is_literal(r) {
            let rt = self.check_value(r, hint)?;
            let lt = self.check_value(l, Some(&rt))?;
            (lt, rt)
        } else {
            let lt = self.check_value(l, hint)?;
            let rt = self.check_value(r, Some(&lt))?;
            (lt, rt)
        };
        let result = self.binary_rule(op, &lt, &rt, e.line)?;
        if let (Some(f), Some(a), Some(b)) = (lt.float_kind(), self.out.consts.get(&l.id).copied(), self.out.consts.get(&r.id).copied()) {
            self.fold(e, fold_float(op, f, a, b));
            return Ok(result);
        }
        self.fold_binary(e, op, &lt, l, r)?;
        Ok(result)
    }

    /// The operand rules of an arithmetic, bitwise, shift or comparison operator, and the type of its result.
    fn binary_rule(&self, op: BinOp, lt: &Type, rt: &Type, line: u32) -> R<Type> {
        if matches!(op, BinOp::Shl | BinOp::Shr) {
            if !lt.is_int() || !rt.is_int() {
                return self.fail(line, "shifts need integer operands");
            }
        } else if op.is_comparison() {
            let ok = match (lt.unlabeled(), rt.unlabeled()) {
                (a, b) if a.is_int() && b.is_int() => a == b,
                (a, b) if a.is_float() && b.is_float() => a == b,
                (Type::Bool, Type::Bool) => matches!(op, BinOp::Eq | BinOp::Ne),
                (a, b) if a.is_ptr() && b.is_ptr() => a == b && matches!(op, BinOp::Eq | BinOp::Ne),
                _ => false,
            };
            if !ok {
                return self.fail(line, format!("cannot compare {} with {}", self.show(lt), self.show(rt)));
            }
        } else if lt.is_float() && lt.unlabeled() == rt.unlabeled() {
            if op == BinOp::Rem {
                return self.fail(line, "% needs integers; the remainder of floating-point values is math_fmod in /lib/math.tmxl");
            }
            if !matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div) {
                return self.fail(line, format!("{} needs integers, found {}", op.symbol(), self.show(lt)));
            }
        } else if !(lt.is_int() && lt.unlabeled() == rt.unlabeled()) {
            return self.fail(
                line,
                format!("{} needs two integers of the same type, found {} and {}", op.symbol(), self.show(lt), self.show(rt)),
            );
        }
        let secret = lt.is_secret() || rt.is_secret();
        if secret && matches!(op, BinOp::Div | BinOp::Rem) {
            return self.fail(line, "division by or of a secret value is not constant-time");
        }
        let plain = if op.is_comparison() { Type::Bool } else { lt.unlabeled().clone() };
        Ok(Type::labeled(plain, secret))
    }

    /// Folds an integer operator of two constant operands.
    fn fold_binary(&mut self, e: &Expr, op: BinOp, lt: &Type, l: &Expr, r: &Expr) -> R<()> {
        if let (Some(a), Some(b)) = (self.out.consts.get(&l.id).copied(), self.out.consts.get(&r.id).copied()) {
            let k = lt.int_kind().unwrap_or(IntKind::U64);
            let signed = k.signed();
            let (sa, sb) = (a as i64, b as i64);
            let v = match op {
                BinOp::Add => a.wrapping_add(b),
                BinOp::Sub => a.wrapping_sub(b),
                BinOp::Mul => a.wrapping_mul(b),
                BinOp::Div => {
                    if b == 0 {
                        return self.fail(e.line, "division by zero in constant");
                    }
                    if signed { sa.wrapping_div(sb) as u64 } else { a / b }
                }
                BinOp::Rem => {
                    if b == 0 {
                        return self.fail(e.line, "division by zero in constant");
                    }
                    if signed { sa.wrapping_rem(sb) as u64 } else { a % b }
                }
                BinOp::Shl => a.wrapping_shl(b as u32),
                BinOp::Shr => {
                    if signed { (sa >> (b & 63)) as u64 } else { a >> (b & 63) }
                }
                BinOp::BitAnd => a & b,
                BinOp::BitOr => a | b,
                BinOp::BitXor => a ^ b,
                BinOp::Eq => (a == b) as u64,
                BinOp::Ne => (a != b) as u64,
                BinOp::Lt => (if signed { sa < sb } else { a < b }) as u64,
                BinOp::Le => (if signed { sa <= sb } else { a <= b }) as u64,
                BinOp::Gt => (if signed { sa > sb } else { a > b }) as u64,
                BinOp::Ge => (if signed { sa >= sb } else { a >= b }) as u64,
                BinOp::And | BinOp::Or => unreachable!(),
            };
            let v = if op.is_comparison() { v } else { k.normalize(v) };
            self.fold(e, v);
        }
        Ok(())
    }

    fn check_call(&mut self, e: &Expr, callee: &Expr, args: &[Expr]) -> R<Type> {
        // The name `arena` comes only from the keyword, so nothing can hide these intrinsics.
        if let ExprKind::Field(base, op) = &callee.kind
            && matches!(&base.kind, ExprKind::Name(ns) if ns == "arena")
        {
            return self.check_arena_call(e, op, args);
        }
        if let ExprKind::Field(base, name) = &callee.kind {
            if let ExprKind::Name(ns) = &base.kind {
                let shadowed = self.scopes.iter().any(|s| s.contains_key(ns))
                    || self.params.iter().any(|(p, _)| p == ns)
                    || self.static_index.contains_key(ns);
                if !shadowed && ns == "atomic" {
                    return self.check_atomic(e, name, args);
                }
                if !shadowed && ns == "float" {
                    return self.check_float_call(e, name, args);
                }
                if !shadowed && (ns == "cpu" || ns == "mem" || ns == "sys") {
                    if self.restricted && ns == "cpu" && name != "pause" {
                        return self.fail(e.line, "cpu intrinsics are not allowed in a run program");
                    }
                    let intr = match intrinsic(ns, name) {
                        Some(i) => i,
                        None => return self.fail(e.line, format!("unknown intrinsic {}.{}", ns, name)),
                    };
                    if self.target != Target::X86_64 && ns == "cpu" && X86_ONLY_CPU.contains(&name.as_str()) {
                        return self.fail(e.line, self.x86_only(&format!("cpu.{} is", name)));
                    }
                    if self.target == Target::Wasm32 && ns == "cpu" && name != "pause" {
                        return self.fail(e.line, self.not_on_wasm(&format!("cpu.{} is", name)));
                    }
                    if ns == "sys" {
                        if self.ctx == Ctx::Core {
                            return self.fail(e.line, format!("sys.{} cannot be used in context core", name));
                        }
                        if self.in_proc && self.core_reason[self.cur].is_none() {
                            self.core_reason[self.cur] = Some(format!("it uses sys.{}", name));
                        }
                    }
                    self.check_args(&intr.params, args, e.line, &format!("{}.{}", ns, name))?;
                    let ret = intr.ret.clone();
                    self.out.intrinsics.insert(e.id, intr);
                    return Ok(ret);
                }
            }
        }
        let mut direct = None;
        let sig = match &callee.kind {
            ExprKind::Name(n) if self.lookup_local_or_param(n).is_none() && self.proc_index.contains_key(n) => {
                let i = self.proc_index[n];
                self.out.names.insert(callee.id, NameRef::Proc(i));
                let sig = self.out.procs[i].sig.clone();
                self.record(callee, Type::Proc(sig.clone()));
                direct = Some(i);
                sig
            }
            _ => match self.check_value(callee, None)? {
                Type::Proc(sig) => {
                    if self.ctx == Ctx::Core && sig.ctx != Ctx::Core {
                        return self.fail(e.line, "a call through a procedure value in context core needs a procedure type in core");
                    }
                    if self.in_proc && self.enter_outer.is_empty() && self.core_reason[self.cur].is_none() {
                        self.core_reason[self.cur] = Some("it calls through a procedure value".to_string());
                    }
                    if self.ctx == Ctx::Worker && sig.ctx != Ctx::Worker && sig.ctx != Ctx::Any {
                        return self.fail(e.line, "a call through a procedure value in context worker needs a procedure type in worker or any");
                    }
                    if self.in_proc && self.enter_outer.is_empty() && sig.ctx != Ctx::Worker && self.worker_reason[self.cur].is_none() {
                        self.worker_reason[self.cur] = Some("it calls through a procedure value".to_string());
                    }
                    if let Some(d) = self.dom_of(self.ctx)
                        && self.dom_of(sig.ctx) != Some(d)
                    {
                        let dn = &self.out.domains[d].name;
                        return self.fail(e.line, format!("a call through a procedure value in domain {} needs a procedure type in {}", dn, dn));
                    }
                    self.note_reach(REACH_FIRST, "it calls through a procedure value".to_string());
                    sig
                }
                other => return self.fail(e.line, format!("{} cannot be called", self.show(&other))),
            },
        };
        if let Some(i) = direct
            && self.in_proc
        {
            self.core_calls[self.cur].push(i);
            if self.ctx == Ctx::Any {
                self.dom_calls[self.cur].push(i);
            }
            if self.ctx == Ctx::Core && sig.ctx == Ctx::Any {
                self.core_pending.push((i, self.file.clone(), e.line));
            }
            if self.ctx == Ctx::Worker && sig.ctx == Ctx::Any {
                self.worker_pending.push((i, self.file.clone(), e.line));
            }
            if self.ctx != Ctx::Any && sig.ctx == Ctx::Any && !self.out.domains.is_empty() {
                self.domain_pending.push((i, self.ctx, self.file.clone(), e.line));
            }
        }
        if !self.callable(sig.ctx, self.ctx) {
            let what = match &callee.kind {
                ExprKind::Name(n) => format!("'{}'", n),
                _ => "this procedure".to_string(),
            };
            return self.fail(
                e.line,
                format!("cannot call {} (context {}) from context {}", what, self.ctx_name(sig.ctx), self.ctx_name(self.ctx)),
            );
        }
        self.check_args(&sig.params, args, e.line, "call")?;
        Ok((*sig.ret).clone())
    }

    /// `atomic.load(p)`, `store(p, v)`, `swap(p, v)`, `cas(p, old, new)` and `add(p, v)` (ADR 0066) on a pointer to a 64-bit integer type.
    /// The `float.` intrinsics (ADR 0111): the square root, bit patterns, the exception flags and the rounding mode.
    fn check_float_call(&mut self, e: &Expr, name: &str, args: &[Expr]) -> R<Type> {
        if self.no_float {
            return self.fail(e.line, NO_FLOAT);
        }
        if name == "sqrt" || name == "bits" {
            if args.len() != 1 {
                return self.fail(e.line, format!("float.{} takes 1 arguments, {} given", name, args.len()));
            }
            let t = self.check_value(&args[0], None)?;
            let f = match t.float_kind() {
                Some(f) => f,
                None => return self.fail(args[0].line, format!("float.{} needs a floating-point value, found {}", name, self.show(&t))),
            };
            let (iname, ret): (&'static str, Type) = match (name, f) {
                ("sqrt", FloatKind::F64) => ("sqrt", t.unlabeled().clone()),
                ("sqrt", FloatKind::F32) => ("sqrt32", t.unlabeled().clone()),
                ("bits", FloatKind::F64) => ("bits", Type::u64()),
                _ => ("bits32", Type::Int(IntKind::U32)),
            };
            if let Some(v) = self.out.consts.get(&args[0].id).copied() {
                let r = match iname {
                    "sqrt" => f64::from_bits(v).sqrt().to_bits(),
                    "sqrt32" => f32::from_bits(v as u32).sqrt().to_bits() as u64,
                    _ => v,
                };
                self.fold(e, r);
            }
            let params = vec![t.unlabeled().clone()];
            self.out.intrinsics.insert(e.id, Intrinsic { ns: "float", name: iname, params, ret: ret.clone() });
            return Ok(ret);
        }
        let (iname, params, ret): (&'static str, Vec<Type>, Type) = match name {
            "from_bits" => ("from_bits", vec![Type::u64()], Type::Float(FloatKind::F64)),
            "from_bits32" => ("from_bits32", vec![Type::Int(IntKind::U32)], Type::Float(FloatKind::F32)),
            "flags" | "clear_flags" if self.target == Target::Wasm32 => {
                return self.fail(e.line, self.not_on_wasm(&format!("float.{} is", name)));
            }
            "flags" => ("flags", vec![], Type::u64()),
            "clear_flags" => ("clear_flags", vec![], Type::Unit),
            "rounding" => ("rounding", vec![], Type::u64()),
            "set_rounding" => ("set_rounding", vec![Type::u64()], Type::Unit),
            _ => return self.fail(e.line, format!("unknown intrinsic float.{}", name)),
        };
        self.check_args(&params, args, e.line, &format!("float.{}", name))?;
        if iname.starts_with("from_bits")
            && let Some(v) = self.out.consts.get(&args[0].id).copied()
        {
            self.fold(e, v);
        }
        self.out.intrinsics.insert(e.id, Intrinsic { ns: "float", name: iname, params, ret: ret.clone() });
        Ok(ret)
    }

    fn check_atomic(&mut self, e: &Expr, name: &str, args: &[Expr]) -> R<Type> {
        let (count, name_static): (usize, &'static str) = match name {
            "load" => (1, "load"),
            "store" => (2, "store"),
            "swap" => (2, "swap"),
            "add" => (2, "add"),
            "cas" => (3, "cas"),
            _ => return self.fail(e.line, format!("unknown intrinsic atomic.{}", name)),
        };
        if args.len() != count {
            return self.fail(e.line, format!("atomic.{} takes {} arguments, found {}", name, count, args.len()));
        }
        let pt = self.check_value(&args[0], None)?;
        let elem = match &pt {
            Type::Ptr(Space::Mem | Space::Frame, t) if !t.is_secret() && t.int_kind().is_some_and(|k| k.bytes() == 8 && !k.is_big_endian()) => (**t).clone(),
            other => return self.fail(e.line, format!("atomic.{} needs a pointer to a 64-bit integer, found {}", name, self.show(other))),
        };
        // AArch64's exclusive and ordered loads fault on a word off its 8-byte boundary, as WebAssembly's atomics trap; records have no padding (ADR 0130, ADR 0158).
        if matches!(self.target, Target::Aarch64 | Target::Wasm32)
            && let ExprKind::AddrOf(place) = &args[0].kind
            && let Some(off) = self.word_offset(place)
            && off % 8 != 0
        {
            return self.fail(e.line, format!("atomic.{} needs an 8-byte aligned word on {}; this one lies at byte {} of its record", name, self.target.name(), off));
        }
        for a in &args[1..] {
            let at = self.check_value(a, Some(&elem))?;
            self.require_compatible(&elem, &at, a.line)?;
        }
        let ret = match name_static {
            "load" | "swap" | "add" => elem.clone(),
            "cas" => Type::Bool,
            _ => Type::Unit,
        };
        let mut params = vec![pt];
        params.extend(std::iter::repeat_n(elem, count - 1));
        self.out.intrinsics.insert(e.id, Intrinsic { ns: "atomic", name: name_static, params, ret: ret.clone() });
        Ok(ret)
    }

    /// `arena.new(A)`, `arena.new(A, n)`, `arena.used(A)` and `arena.reset(L)`; the parser makes the first argument a name.
    fn check_arena_call(&mut self, e: &Expr, op: &str, args: &[Expr]) -> R<Type> {
        let max = match op {
            "new" => 2,
            "used" | "reset" => 1,
            _ => return self.fail(e.line, format!("unknown intrinsic arena.{}", op)),
        };
        if args.is_empty() || args.len() > max {
            let want = if max == 2 { "1 or 2" } else { "1" };
            return self.fail(e.line, format!("arena.{} takes {} arguments, {} given", op, want, args.len()));
        }
        let name = match &args[0].kind {
            ExprKind::Name(n) => n,
            _ => return self.fail(e.line, "internal error: an arena intrinsic without a name"),
        };
        if op == "reset" {
            let l = match self.lifetime_index.get(name) {
                Some(l) => *l,
                None => return self.fail(e.line, format!("unknown lifetime '{}'", name)),
            };
            // A lifetime that is a domain is reset in an enter of it right from thread, boot or core, where no pointer into it lives.
            let entered = self.ctx == Ctx::Life(l)
                && self.out.lifetimes[l].domain.is_some()
                && matches!(self.enter_outer.last(), Some(Ctx::Thread | Ctx::Boot | Ctx::Core));
            if !self.in_proc || !(matches!(self.ctx, Ctx::Thread | Ctx::Boot) || entered) {
                if self.out.lifetimes[l].domain.is_some() {
                    return self.fail(e.line, "arena.reset can only be used in context thread or boot, or in enter of its domain from there");
                }
                return self.fail(e.line, "arena.reset can only be used in context thread or boot");
            }
            self.out.arena_ops.insert(e.id, ArenaOp::Reset(l));
            return Ok(Type::Unit);
        }
        let a = match self.arena_index.get(name) {
            Some(a) => *a,
            None => return self.fail(e.line, format!("unknown arena '{}'", name)),
        };
        self.require_arena_ctx(a, e.line)?;
        if op == "used" {
            self.out.arena_ops.insert(e.id, ArenaOp::Used(a));
            return Ok(Type::u64());
        }
        if let Some(n) = args.get(1) {
            let t = self.check_value(n, Some(&Type::u64()))?;
            if !t.is_int() {
                return self.fail(n.line, "the count of arena.new must be an integer");
            }
            if t.is_secret() {
                return self.fail(n.line, "secret values cannot steer control flow");
            }
        }
        self.out.arena_ops.insert(e.id, ArenaOp::New(a));
        Ok(Type::Ptr(Space::Arena(a), Box::new(self.out.arenas[a].elem.clone())))
    }

    /// The arena an index base names: a name that no local or parameter hides.
    fn arena_base(&self, base: &Expr) -> Option<usize> {
        match &base.kind {
            ExprKind::Name(n) if self.lookup_local_or_param(n).is_none() => self.arena_index.get(n).copied(),
            _ => None,
        }
    }

    /// Rule 6: allocation, `arena.used` and the elements of an arena only in procedures of its lifetime.
    fn require_arena_ctx(&self, a: usize, line: u32) -> R<()> {
        let info = &self.out.arenas[a];
        if self.in_proc && self.ctx == Ctx::Life(info.life) {
            return Ok(());
        }
        self.fail(line, format!("arena {} can only be used in context {}", info.name, self.out.lifetimes[info.life].name))
    }

    fn lookup_local_or_param(&self, n: &str) -> Option<()> {
        if self.scopes.iter().any(|s| s.contains_key(n)) || self.params.iter().any(|(p, _)| p == n) {
            Some(())
        } else {
            None
        }
    }

    fn check_args(&mut self, params: &[Type], args: &[Expr], line: u32, what: &str) -> R<()> {
        if params.len() != args.len() {
            return self.fail(line, format!("{} takes {} arguments, {} given", what, params.len(), args.len()));
        }
        for (p, a) in params.iter().zip(args) {
            let t = self.check_value(a, Some(p))?;
            if matches!(p, Type::Ptr(Space::Mem, e) if **e == Type::Unit) {
                match &t {
                    Type::Ptr(Space::Port | Space::Mmio | Space::Phys | Space::Guest, _) | Type::Int(_) | Type::Float(_) | Type::Bool | Type::Str | Type::Unit | Type::Proc(_) => {
                        return self.fail(a.line, format!("expected a pointer into memory, found {}", self.show(&t)));
                    }
                    _ if t.is_number() => {
                        return self.fail(a.line, format!("expected a pointer into memory, found {}", self.show(&t)));
                    }
                    _ => continue,
                }
            }
            if Self::frame_to_mem(p, &t) {
                self.out.frame_escapes += 1;
                continue;
            }
            if Self::arena_to_mem(p, &t) {
                self.out.arena_escapes += 1;
                continue;
            }
            if let Some(frame) = Self::secret_to_plain(p, &t) {
                self.out.secret_escapes += 1;
                if frame {
                    self.out.frame_escapes += 1;
                }
                continue;
            }
            self.require_compatible(p, &t, a.line)?;
        }
        Ok(())
    }

    /// A secret@ pointer, also a frame@ one to secret elements, may be handed to a plain mem@ parameter; the result says whether it was frame@.
    fn secret_to_plain(want: &Type, got: &Type) -> Option<bool> {
        match (want, got) {
            (Type::Ptr(Space::Mem, a), Type::Ptr(space @ (Space::Mem | Space::Frame), b))
                if !a.is_secret() && b.is_secret() && **a == *b.unlabeled() =>
            {
                Some(*space == Space::Frame)
            }
            _ => None,
        }
    }

    /// A frame@ pointer may be handed to a mem@ parameter; the callee cannot keep it beyond the call by the same rules.
    fn frame_to_mem(want: &Type, got: &Type) -> bool {
        matches!((want, got), (Type::Ptr(Space::Mem, a), Type::Ptr(Space::Frame, b)) if a == b)
    }

    /// An arena pointer may be handed to a mem@ parameter with the same target (ADR 0020).
    fn arena_to_mem(want: &Type, got: &Type) -> bool {
        matches!((want, got), (Type::Ptr(Space::Mem, a), Type::Ptr(Space::Arena(_), b)) if a == b)
    }

    fn is_local_name(&self, e: &Expr) -> bool {
        matches!(e.kind, ExprKind::Name(_)) && matches!(self.out.names.get(&e.id), Some(NameRef::Local(_)))
    }

    /// A use of a guest@ binding (ADR 0088): the whole binding or a path into it, once, and in a loop entered after the binding only when a counter of every such loop indexes the path.
    fn guest_use(&mut self, key: GuestKey, name: &str, path: Vec<GuestComp>, counters: &[usize], line: u32) -> R<()> {
        let depth = self.guest_state.get(&key).map(|s| s.depth).unwrap_or(0);
        if (depth..self.loop_depth).any(|d| !counters.contains(&d)) {
            return self.fail(
                line,
                format!("guest@ pointer '{}' is used in a loop it was bound outside; bind it in the loop or index it with the loop's counter", name),
            );
        }
        let state = self.guest_state.entry(key).or_insert(GuestState { depth: 0, used: Vec::new() });
        if state.used.iter().any(|q| guest_paths_overlap(&path, q)) {
            return err(&self.file, line, format!("guest@ pointer '{}' was already used; a place in the guest is read once", name));
        }
        state.used.push(path);
        Ok(())
    }

    /// `&` of a path into a guest@ binding uses that path once; a `for` counter as an index covers its loop.
    fn guest_addr(&mut self, inner: &Expr, root: &Expr) -> R<()> {
        let key = match self.out.names.get(&root.id) {
            Some(NameRef::Local(i)) if is_guest(&self.locals[*i].ty) => (false, *i),
            Some(NameRef::Param(i)) if is_guest(&self.params[*i].1) => (true, *i),
            _ => return Ok(()),
        };
        let name = match &root.kind {
            ExprKind::Name(n) => n.clone(),
            _ => return Ok(()),
        };
        let mut path = Vec::new();
        let mut counters = Vec::new();
        let mut e = inner;
        loop {
            match &e.kind {
                ExprKind::Field(b, f) => {
                    path.push(GuestComp::Field(f.clone()));
                    e = b;
                }
                ExprKind::Index(b, i) => {
                    if let Some(&v) = self.out.consts.get(&i.id) {
                        path.push(GuestComp::At(v));
                    } else {
                        if let Some(NameRef::Local(slot)) = self.out.names.get(&i.id)
                            && let Some(&d) = self.for_depth.get(slot)
                        {
                            counters.push(d);
                        }
                        path.push(GuestComp::Any);
                    }
                    e = b;
                }
                _ => break,
            }
        }
        path.reverse();
        self.guest_use(key, &name, path, &counters, inner.line)
    }
}

/// The type of a frozen static: integers, booleans, strings and arrays of them.
fn frozen_type(t: &Type) -> bool {
    match t {
        Type::Int(_) | Type::Float(_) | Type::Bool | Type::Str | Type::Named(..) => true,
        Type::Array(e, _) => frozen_type(e),
        _ => false,
    }
}

/// Notes the root name of every assignment target and every address taken in a statement.
fn note_written_stmt(s: &Stmt, w: &mut HashSet<String>) {
    let block = |b: &[Stmt], w: &mut HashSet<String>| b.iter().for_each(|st| note_written_stmt(st, w));
    match &s.kind {
        StmtKind::Bind { value, .. } => {
            if let Some(v) = value {
                note_written_expr(v, w);
            }
        }
        StmtKind::Assign { target, value, .. } => {
            let mut root = target;
            loop {
                match &root.kind {
                    ExprKind::Field(b, _) | ExprKind::Index(b, _) | ExprKind::Deref(b) => root = b,
                    _ => break,
                }
            }
            if let ExprKind::Name(n) = &root.kind {
                w.insert(n.clone());
            }
            note_written_expr(target, w);
            note_written_expr(value, w);
        }
        StmtKind::If { arms, otherwise } => {
            for (c, b) in arms {
                note_written_expr(c, w);
                block(b, w);
            }
            if let Some(b) = otherwise {
                block(b, w);
            }
        }
        StmtKind::While { cond, body, .. } => {
            note_written_expr(cond, w);
            block(body, w);
        }
        StmtKind::Loop { body, .. } => block(body, w),
        StmtKind::For { from, to, step, body, .. } => {
            note_written_expr(from, w);
            note_written_expr(to, w);
            if let Some(e) = step {
                note_written_expr(e, w);
            }
            block(body, w);
        }
        StmtKind::Return(Some(e)) | StmtKind::Expr(e) => note_written_expr(e, w),
        StmtKind::Match { subject, arms, otherwise } => {
            note_written_expr(subject, w);
            for a in arms {
                for i in &a.items {
                    note_written_expr(&i.lo, w);
                    if let Some(e) = &i.hi {
                        note_written_expr(e, w);
                    }
                }
                block(&a.body, w);
            }
            if let Some(b) = otherwise {
                block(b, w);
            }
        }
        StmtKind::Locked { take, give, body, .. } => {
            note_written_expr(take, w);
            note_written_expr(give, w);
            block(body, w);
        }
        StmtKind::Return(None) | StmtKind::Break(_) | StmtKind::Continue(_) => {}
    }
}

/// The key of a value of an integer or bool type, which orders signed values as unsigned keys.
fn value_key(t: &Type, v: u64) -> u64 {
    if t.int_kind().is_some_and(|k| k.signed()) { v ^ (1 << 63) } else { v }
}

fn value_unkey(t: &Type, k: u64) -> u64 {
    value_key(t, k)
}

/// The smallest and the largest key of the values of an integer or bool type.
fn value_keys(t: &Type) -> (u64, u64) {
    let max = match t.int_kind() {
        None => 1,
        Some(k) => match k.bytes() {
            1 => 0xFF,
            2 => 0xFFFF,
            4 => 0xFFFF_FFFF,
            _ => u64::MAX,
        },
    };
    match t.int_kind() {
        Some(k) if k.signed() => {
            let half = max >> 1;
            ((half + 1).wrapping_neg() ^ (1 << 63), half ^ (1 << 63))
        }
        _ => (0, max),
    }
}

/// A value in a message: `true` or `false` for a bool, signed for a signed type.
fn show_value(t: &Type, v: u64) -> String {
    match t.int_kind() {
        None if v == 0 => "false".to_string(),
        None => "true".to_string(),
        Some(k) if k.signed() => (v as i64).to_string(),
        Some(_) => v.to_string(),
    }
}

/// The sign bit of a floating-point pattern.
fn float_sign(f: FloatKind) -> u64 {
    match f {
        FloatKind::F32 => 1 << 31,
        FloatKind::F64 => 1 << 63,
    }
}

/// Folds `as` of a constant: integers normalize, conversions into floating point round to nearest-even, and floating point into an integer truncates and saturates (NaN gives 0).
fn convert_const(v: u64, from: &Type, to: &Type) -> u64 {
    let signed = from.int_kind().map(IntKind::signed).unwrap_or(false);
    let x = match from.float_kind() {
        Some(FloatKind::F64) => Some(f64::from_bits(v)),
        Some(FloatKind::F32) => Some(f32::from_bits(v as u32) as f64),
        None => None,
    };
    match (to.float_kind(), to.int_kind()) {
        (Some(FloatKind::F64), _) => match x {
            Some(x) => x.to_bits(),
            None if signed => (v as i64 as f64).to_bits(),
            None => (v as f64).to_bits(),
        },
        (Some(FloatKind::F32), _) => match (from.float_kind(), x) {
            (Some(FloatKind::F32), _) => v,
            (_, Some(x)) => (x as f32).to_bits() as u64,
            _ if signed => (v as i64 as f32).to_bits() as u64,
            _ => (v as f32).to_bits() as u64,
        },
        (None, Some(k)) => match x {
            Some(x) => match k.view() {
                IntKind::U8 => x as u8 as u64,
                IntKind::U16 => x as u16 as u64,
                IntKind::U32 => x as u32 as u64,
                IntKind::I32 => x as i32 as i64 as u64,
                IntKind::I64 => x as i64 as u64,
                IntKind::I8 => x as i8 as i64 as u64,
                IntKind::I16 => x as i16 as i64 as u64,
                _ => x as u64,
            },
            None => k.normalize(v),
        },
        (None, None) => v,
    }
}

/// Folds an arithmetic operator or a comparison of two floating-point constants with the processor's own IEEE operations.
fn fold_float(op: BinOp, f: FloatKind, a: u64, b: u64) -> u64 {
    match f {
        FloatKind::F64 => {
            let (x, y) = (f64::from_bits(a), f64::from_bits(b));
            match op {
                BinOp::Add => (x + y).to_bits(),
                BinOp::Sub => (x - y).to_bits(),
                BinOp::Mul => (x * y).to_bits(),
                BinOp::Div => (x / y).to_bits(),
                BinOp::Eq => (x == y) as u64,
                BinOp::Ne => (x != y) as u64,
                BinOp::Lt => (x < y) as u64,
                BinOp::Le => (x <= y) as u64,
                BinOp::Gt => (x > y) as u64,
                _ => (x >= y) as u64,
            }
        }
        FloatKind::F32 => {
            let (x, y) = (f32::from_bits(a as u32), f32::from_bits(b as u32));
            match op {
                BinOp::Add => (x + y).to_bits() as u64,
                BinOp::Sub => (x - y).to_bits() as u64,
                BinOp::Mul => (x * y).to_bits() as u64,
                BinOp::Div => (x / y).to_bits() as u64,
                BinOp::Eq => (x == y) as u64,
                BinOp::Ne => (x != y) as u64,
                BinOp::Lt => (x < y) as u64,
                BinOp::Le => (x <= y) as u64,
                BinOp::Gt => (x > y) as u64,
                _ => (x >= y) as u64,
            }
        }
    }
}

/// Notes the root name of every address taken in an expression.
fn note_written_expr(e: &Expr, w: &mut HashSet<String>) {
    match &e.kind {
        ExprKind::AddrOf(b) => {
            // The bytes of a string lie in the read-only constants, so their address leaves the static as it is.
            let mut root = &**b;
            let mut text = false;
            loop {
                match &root.kind {
                    ExprKind::Field(x, f) => {
                        text |= f == "bytes";
                        root = x
                    }
                    ExprKind::Index(x, _) | ExprKind::Deref(x) => root = x,
                    _ => break,
                }
            }
            if let ExprKind::Name(n) = &root.kind
                && !text
            {
                w.insert(n.clone());
            }
            note_written_expr(b, w);
        }
        ExprKind::Field(b, _) | ExprKind::Deref(b) | ExprKind::Unary(_, b) | ExprKind::Cast(b, _) | ExprKind::Trust(_, b) => {
            note_written_expr(b, w)
        }
        ExprKind::Is(b, _) | ExprKind::IsBind(b, _, _) => note_written_expr(b, w),
        ExprKind::Index(a, b) | ExprKind::Binary(_, a, b) => {
            note_written_expr(a, w);
            note_written_expr(b, w);
        }
        ExprKind::Call(f, args) => {
            note_written_expr(f, w);
            args.iter().for_each(|a| note_written_expr(a, w));
        }
        ExprKind::ArrayLit(items) => items.iter().for_each(|a| note_written_expr(a, w)),
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Str(_) | ExprKind::Name(_) | ExprKind::Sizeof(_) | ExprKind::Embed(_) => {}
    }
}
