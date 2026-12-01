//! Arenas with lifetimes (ADR 0020): syntax, the checker rules 1 to 10, the code sequences and programs run on the host.

use std::path::Path;

use super::ast::*;
use super::codegen::{EntryKind, Output, generate};
use super::host_tests::{generate_mode, run_program};
use super::lexer::{Kw, Tok, lex};
use super::parse_source;
use super::sema::{ArenaOp, Checked, check_with};
use super::types::{IntKind, Type};
use crate::host;

fn parse_ok(src: &str) -> Program {
    let mut id = 0;
    parse_source(src, "test.tmxl", &mut id).unwrap_or_else(|e| panic!("{}", e))
}

fn parse_err(src: &str) -> String {
    let mut id = 0;
    match parse_source(src, "test.tmxl", &mut id) {
        Ok(_) => panic!("expected a parse error for {:?}", src),
        Err(e) => e,
    }
}

fn check_mode(src: &str, restricted: bool) -> Result<Checked, String> {
    let mut id = 0;
    let prog = parse_source(src, "test.tmxl", &mut id)?;
    check_with(&prog, Path::new("."), false, restricted)
}

fn ok(src: &str) -> Checked {
    check_mode(src, false).unwrap_or_else(|e| panic!("{}", e))
}

/// The program fails with exactly `error`, with and without the restriction.
fn fails(src: &str, error: &str) {
    assert_eq!(check_mode(src, false).err().as_deref(), Some(error), "unrestricted check of {:?}", src);
    assert_eq!(check_mode(src, true).err().as_deref(), Some(error), "restricted check of {:?}", src);
}

/// Seventeen lines: a record and a union holding pointers into `compile`, four arenas of `compile`, one of `scratch`, a root and kmain.
const PRELUDE: &str = "record Node
    value: u64
    next: nodes@Node
end
union Item
    Leaf: u64
    Ref: nodes@Node
    Empty
end
arena nodes : [Node; 4] in compile
arena spare : [Node; 2] in compile
arena items : [Item; 4] in compile
arena bytes : [u8; 64] in compile
arena words : [u64; 4] in scratch
static head : nodes@Node
proc kmain(u: u64) in boot
end
";

/// The prelude followed by `body`, whose first line is line 18.
fn with(body: &str) -> String {
    format!("{}{}", PRELUDE, body)
}

fn at(line: u32, msg: &str) -> String {
    format!("test.tmxl:{}: {}", line, msg)
}

// ---- lexer and parser ----

#[test]
fn arena_is_the_39th_keyword() {
    let toks = lex("arena type").unwrap();
    assert_eq!(toks[0].tok, Tok::Kw(Kw::Arena));
    assert_eq!(toks[1].tok, Tok::Kw(Kw::Type));
    assert_eq!(Kw::Arena.name(), "arena");
    let e = parse_err("proc f(arena: u8)\nend\n");
    assert!(e.contains("test.tmxl:1: expected a name, found 'arena'"), "{}", e);
    let e = parse_err("static arena: u8\n");
    assert!(e.contains("expected a name, found 'arena'"), "{}", e);
}

#[test]
fn arena_declarations_parse_in_static_order() {
    let p = parse_ok("static a: u8\narena nodes : [Node; 16] in compile\nstatic c: u8\narena more : [u64; N + 1] in scratch -- note\n");
    let decls: Vec<(&str, Option<&str>, u32)> = p.statics.iter().map(|s| (s.name.as_str(), s.arena.as_deref(), s.line)).collect();
    assert_eq!(decls, [("a", None, 1), ("nodes", Some("compile"), 2), ("c", None, 3), ("more", Some("scratch"), 4)]);
    assert!(p.statics[1].init.is_none());
    match &p.statics[1].ty {
        TypeExpr::Array(elem, n) => {
            assert!(matches!(elem.as_ref(), TypeExpr::Name(t) if t == "Node"));
            assert!(matches!(n.kind, ExprKind::Int(16)));
        }
        other => panic!("expected an array type, found {:?}", other),
    }
    let e = parse_err("arena mem : [u8; 4] in compile\n");
    assert!(e.contains("test.tmxl:1: 'mem' is a built-in space, not an arena"), "{}", e);
    for space in ["port", "mmio", "phys", "frame"] {
        let e = parse_err(&format!("arena {} : [u8; 4] in compile\n", space));
        assert!(e.contains(&format!("'{}' is a built-in space, not an arena", space)), "{}", e);
    }
    let e = parse_err("arena a : u8 in compile\n");
    assert!(e.contains("test.tmxl:1: an arena is declared as: arena name : [T; N] in lifetime"), "{}", e);
    let e = parse_err("arena a : @u8 in compile\n");
    assert!(e.contains("an arena is declared as: arena name : [T; N] in lifetime"), "{}", e);
    for ctx in ["boot", "irq", "thread", "any"] {
        let e = parse_err(&format!("arena a : [u8; 4] in {}\n", ctx));
        assert!(e.contains(&format!("test.tmxl:1: '{}' is a built-in context, not a lifetime", ctx)), "{}", e);
    }
    let e = parse_err("arena a : [u8; 4]\n");
    assert!(e.contains("expected 'in', found end of line"), "{}", e);
    let e = parse_err("arena a : [u8; 4] in compile x\n");
    assert!(e.contains("unexpected 'x' after statement"), "{}", e);
    let e = parse_err("arena a [u8; 4] in compile\n");
    assert!(e.contains("expected ':', found '['"), "{}", e);
    let e = parse_err("arena : [u8; 4] in compile\n");
    assert!(e.contains("expected a name, found ':'"), "{}", e);
    let e = parse_err("arena a : [u8; 4] in 3\n");
    assert!(e.contains("expected a name, found number 3"), "{}", e);
}

#[test]
fn arena_spaces_and_lifetime_contexts_parse_as_names() {
    let p = parse_ok("proc f(p: nodes@Node, q: mem@u8, r: frame@u8, s: foo@@u8) -> compile@u8 in compile\nend\nproc g(h: proc(u64) -> u64 in scratch) in boot\nend\n");
    let params = &p.procs[0].params;
    assert!(matches!(&params[0].ty, TypeExpr::ArenaPtr(n, t) if n == "nodes" && matches!(t.as_ref(), TypeExpr::Name(x) if x == "Node")));
    assert!(matches!(&params[1].ty, TypeExpr::Ptr(Space::Mem, _)));
    assert!(matches!(&params[2].ty, TypeExpr::Ptr(Space::Frame, _)));
    assert!(matches!(&params[3].ty, TypeExpr::ArenaPtr(n, t) if n == "foo" && matches!(t.as_ref(), TypeExpr::Ptr(Space::Mem, _))));
    assert!(matches!(&p.procs[0].ret, Some(TypeExpr::ArenaPtr(n, _)) if n == "compile"));
    assert_eq!(p.procs[0].ctx, CtxExpr::Named("compile".to_string()));
    assert_eq!(p.procs[1].ctx, Ctx::Boot);
    assert!(matches!(&p.procs[1].params[0].ty, TypeExpr::Proc(_, Some(_), CtxExpr::Named(n)) if n == "scratch"));
    let p = parse_ok("handler h at 32 (f: @F)\nend\nproc k()\nend\n");
    assert_eq!((p.procs[0].ctx.clone(), p.procs[1].ctx.clone()), (CtxExpr::Known(Ctx::Irq), CtxExpr::Known(Ctx::Any)));
    let e = parse_err("proc f(p: nodes@)\nend\n");
    assert!(e.contains("expected a name, found ')'"), "{}", e);
}

#[test]
fn arena_intrinsics_and_places_parse() {
    let p = parse_ok(
        "proc f(n: u64) in thread\n    a = arena.new(nodes)\n    b = arena.new(nodes, n + 1)\n    c = arena.used(nodes)\n    arena.reset(compile)\n    d = &nodes[2].value\n    nodes[n] <- 0\n    e = arena.new(nodes).next\nend\n",
    );
    let stmts = match &p.procs[0].body {
        ProcBody::Code(s) => s,
        _ => unreachable!(),
    };
    let call = |s: &Stmt| -> (String, Vec<String>) {
        let e = match &s.kind {
            StmtKind::Bind { value: Some(v), .. } => v,
            StmtKind::Expr(e) => e,
            other => panic!("expected a call, found {:?}", other),
        };
        match &e.kind {
            ExprKind::Call(callee, args) => match &callee.kind {
                ExprKind::Field(base, op) if matches!(&base.kind, ExprKind::Name(n) if n == "arena") => {
                    let args = args
                        .iter()
                        .map(|a| match &a.kind {
                            ExprKind::Name(n) => n.clone(),
                            ExprKind::Binary(BinOp::Add, ..) => "n + 1".to_string(),
                            other => format!("{:?}", other),
                        })
                        .collect();
                    (op.clone(), args)
                }
                other => panic!("expected arena.op, found {:?}", other),
            },
            other => panic!("expected a call, found {:?}", other),
        }
    };
    assert_eq!(call(&stmts[0]), ("new".to_string(), vec!["nodes".to_string()]));
    assert_eq!(call(&stmts[1]), ("new".to_string(), vec!["nodes".to_string(), "n + 1".to_string()]));
    assert_eq!(call(&stmts[2]), ("used".to_string(), vec!["nodes".to_string()]));
    assert_eq!(call(&stmts[3]), ("reset".to_string(), vec!["compile".to_string()]));
    match &stmts[4].kind {
        StmtKind::Bind { value: Some(Expr { kind: ExprKind::AddrOf(inner), .. }), .. } => match &inner.kind {
            ExprKind::Field(base, f) if f == "value" => {
                assert!(matches!(&base.kind, ExprKind::Index(a, _) if matches!(&a.kind, ExprKind::Name(n) if n == "nodes")))
            }
            other => panic!("expected a field, found {:?}", other),
        },
        other => panic!("expected &nodes[2].value, found {:?}", other),
    }
    assert!(matches!(&stmts[5].kind, StmtKind::Assign { target: Expr { kind: ExprKind::Index(..), .. }, .. }));
    assert!(matches!(&stmts[6].kind, StmtKind::Bind { value: Some(Expr { kind: ExprKind::Field(..), .. }), .. }));
    let body = |text: &str| parse_err(&format!("proc f()\n    {}\nend\n", text));
    let e = body("a = arena.new(1)");
    assert!(e.contains("test.tmxl:2: expected a name, found number 1"), "{}", e);
    let e = body("a = arena.new()");
    assert!(e.contains("expected a name, found ')'"), "{}", e);
    let e = body("a = arena.new(nodes,)");
    assert!(e.contains("expected an expression, found ')'"), "{}", e);
    let e = body("a = arena.new");
    assert!(e.contains("expected '(', found end of line"), "{}", e);
    let e = body("a = arena new(nodes)");
    assert!(e.contains("expected '.', found 'new'"), "{}", e);
    let e = body("a = arena");
    assert!(e.contains("expected '.', found end of line"), "{}", e);
    let e = body("a = arena.new(x.y)");
    assert!(e.contains("expected ')', found '.'"), "{}", e);
    let e = parse_err("arena.reset(compile)\n");
    assert!(e.contains("test.tmxl:1: expected a name, found '.'"), "{}", e);
}

// ---- checker ----

#[test]
fn arenas_lifetimes_and_their_statics_are_collected() {
    let c = ok(&with("static after : u64\n"));
    let arenas: Vec<(&str, usize, u64, usize, usize)> =
        c.arenas.iter().map(|a| (a.name.as_str(), a.life, a.count, a.counter, a.elems)).collect();
    assert_eq!(arenas, [("nodes", 0, 4, 0, 1), ("spare", 0, 2, 2, 3), ("items", 0, 4, 4, 5), ("bytes", 0, 64, 6, 7), ("words", 1, 4, 8, 9)]);
    assert_eq!(c.arenas[0].elem, Type::Record(1));
    assert_eq!(c.arenas[4].elem, Type::u64());
    let lifetimes: Vec<(&str, &[usize], &[usize])> =
        c.lifetimes.iter().map(|l| (l.name.as_str(), l.arenas.as_slice(), l.roots.as_slice())).collect();
    assert_eq!(lifetimes, [("compile", &[0, 1, 2, 3][..], &[10][..]), ("scratch", &[4][..], &[][..])]);
    let names: Vec<&str> = c.statics.iter().map(|s| s.name.as_str()).take(12).collect();
    assert_eq!(
        names,
        ["nodes.used", "nodes", "spare.used", "spare", "items.used", "items", "bytes.used", "bytes", "words.used", "words", "head", "after"]
    );
    assert_eq!((&c.statics[0].ty, c.statics[0].size), (&Type::u64(), 8));
    assert_eq!((c.statics[1].size, c.statics[5].size, c.statics[7].size), (64, 64, 64));
    assert!(matches!(&c.statics[1].ty, Type::Array(t, 4) if **t == Type::Record(1)));
    assert!(c.statics[..10].iter().all(|s| matches!(s.init, super::sema::StaticInit::Zero)));
}

#[test]
fn arena_pointers_behave_like_mem_pointers() {
    let c = ok(&with(
        "proc use_ptrs(p: nodes@Node, i: items@Item) -> u64 in compile
    var s: u64 = p^.value + p[0].value + p.value
    q = &p.value
    s <- s + q^
    if p == 0 or p != head then s <- s + 1 end
    var r: nodes@Node = 0
    r <- p.next
    match i
    case Leaf(v) then s <- s + v
    case Ref(n) then s <- s + n.value
    case Empty then
    end
    if i is Empty then s <- s + 1 end
    if i is Leaf(w) then s <- s + w end
    match items[0]
    case Leaf, Ref, Empty then
    end
    b = arena.new(bytes, 8)
    mem.set(b, 0, 8)
    mem.copy(b, &bytes[8], 8)
    return s
end
",
    ));
    let f = c.procs.iter().find(|p| p.name == "use_ptrs").unwrap();
    let local = |n: &str| f.locals.iter().find(|l| l.name == n).unwrap().ty.clone();
    assert_eq!(local("q"), Type::Ptr(Space::Arena(0), Box::new(Type::u64())));
    assert_eq!(local("b"), Type::Ptr(Space::Arena(3), Box::new(Type::Int(IntKind::U8))));
    assert_eq!(local("n"), Type::Ptr(Space::Arena(0), Box::new(Type::Record(1))));
    assert_eq!(f.sig.ctx, Ctx::Life(0));
    assert_eq!((c.arena_escapes, c.frame_escapes), (3, 0));
    let p = |body: &str| with(&format!("proc f(p: nodes@Node, r: @Node, s: spare@Node) -> u64 in compile\n{}\n    return 0\nend\n", body));
    fails(&p("    var q: @Node = p"), &at(19, "expected @Node, found nodes@Node"));
    fails(&p("    var q: nodes@Node = r"), &at(19, "expected nodes@Node, found @Node"));
    fails(&p("    var q: nodes@Node = s"), &at(19, "expected nodes@Node, found spare@Node"));
    fails(&p("    var n: Node\n    var q: nodes@Node = &n"), &at(20, "expected nodes@Node, found frame@Node"));
    fails(&p("    if p == r then end"), &at(19, "cannot compare nodes@Node with @Node"));
    fails(&p("    if p == s then end"), &at(19, "cannot compare nodes@Node with spare@Node"));
    fails(&p("    var q: nodes@u64 = &p.next"), &at(19, "expected nodes@u64, found nodes@nodes@Node"));
    fails(&p("    mem.set(&nodes[0], 0, 8)"), &at(19, "expected @u8, found nodes@Node"));
    fails(&with("proc f(p: nodes@Node) -> @Node in compile\n    return p\nend\n"), &at(19, "expected @Node, found nodes@Node"));
    fails(&with("static keep: @Node\nproc f(p: nodes@Node) in compile\n    keep <- p\nend\n"), &at(20, "expected @Node, found nodes@Node"));
}

#[test]
fn arena_pointers_handed_to_mem_parameters_are_counted() {
    let c = ok(&with(
        "proc take(p: @Node) -> u64
    return p.value
end
proc take_bytes(p: @u8)
end
proc f(p: nodes@Node) -> u64 in compile
    take_bytes(&bytes[0])
    g = take
    var n: Node
    take(&n)
    n2 = sys.write(arena.new(bytes, 2), 2)
    return take(p) + take(&nodes[1]) + g(p)
end
",
    ));
    assert_eq!((c.arena_escapes, c.frame_escapes), (5, 1));
    fails(
        &with("proc take(p: spare@Node)\nend\nproc f(p: nodes@Node) in compile\n    take(p)\nend\n"),
        &at(21, "expected spare@Node, found nodes@Node"),
    );
    fails(&with("proc take(p: @u64)\nend\nproc f(p: nodes@Node) in compile\n    take(p)\nend\n"), &at(21, "expected @u64, found nodes@Node"));
    fails(&with("proc take(p: nodes@Node)\nend\nproc f(p: @Node) in compile\n    take(p)\nend\n"), &at(21, "expected nodes@Node, found @Node"));
    assert_eq!(ok(PRELUDE).arena_escapes, 0);
}

#[test]
fn trust_converts_arena_pointers_but_not_to_device_spaces() {
    let c = ok(&with(
        "proc f(p: nodes@Node, x: u64, m: @Node) -> u64 in compile
    a = trust u64 p
    b = trust nodes@Node x
    c = trust @Node p
    d = trust nodes@Node m
    e = trust spare@Node p
    g = trust @u8 &bytes[0]
    return a
end
",
    ));
    assert_eq!(c.trust_count, 6);
    let refused = "trust cannot convert between an arena pointer and phys@, mmio@ or port@";
    for (param, target) in [
        ("p: nodes@u32", "mmio@u32"),
        ("p: nodes@u32", "phys@u32"),
        ("p: nodes@u8", "port@u8"),
        ("p: mmio@u32", "nodes@u32"),
        ("p: phys@u32", "nodes@u32"),
        ("p: port@u8", "nodes@u8"),
    ] {
        let src = with(&format!("proc f({}) in compile\n    q = trust {} p\nend\n", param, target));
        assert_eq!(check_mode(&src, false).err().as_deref(), Some(at(19, refused).as_str()));
    }
    let src = with("proc f(p: nodes@u32) in compile\n    q = trust u64 p\nend\n");
    assert_eq!(check_mode(&src, true).err().as_deref(), Some(at(19, "trust is not allowed in a run program").as_str()));
}

#[test]
fn lifetime_procedures_are_called_from_their_lifetime_boot_and_thread() {
    use Ctx::*;
    let table = [
        (Any, Life(0), true),
        (Life(0), Life(0), true),
        (Life(0), Boot, true),
        (Life(0), Thread, true),
        (Thread, Boot, true),
        (Life(0), Any, false),
        (Life(0), Irq, false),
        (Life(0), Life(1), false),
        (Thread, Life(0), false),
        (Boot, Life(0), false),
        (Boot, Thread, false),
        (Irq, Boot, false),
        (Thread, Irq, false),
    ];
    for (callee, caller, allowed) in table {
        assert_eq!(Ctx::callable_from(callee, caller), allowed, "{:?} from {:?}", callee, caller);
    }
    ok(&with(
        "proc c1() in compile
end
proc a1()
end
proc c2() in compile
    c1()
    a1()
end
proc t1() in thread
    c1()
end
proc b1() in boot
    t1()
    c1()
    var f: proc() in compile = c1
    f()
end
",
    ));
    let calls = |caller: &str, callee: &str| with(&format!("proc c1() in compile\nend\nproc t1() in thread\nend\nproc b1() in boot\nend\nproc f() in {}\n    {}()\nend\n", caller, callee));
    fails(&calls("any", "c1"), &at(25, "cannot call 'c1' (context compile) from context any"));
    fails(&calls("irq", "c1"), &at(25, "cannot call 'c1' (context compile) from context irq"));
    fails(&calls("scratch", "c1"), &at(25, "cannot call 'c1' (context compile) from context scratch"));
    fails(&calls("compile", "t1"), &at(25, "cannot call 't1' (context thread) from context compile"));
    fails(&calls("compile", "b1"), &at(25, "cannot call 'b1' (context boot) from context compile"));
    fails(&calls("thread", "b1"), &at(25, "cannot call 'b1' (context boot) from context thread"));
    fails(
        &with("proc c1() in compile\nend\nproc f()\n    var g: proc() in compile = c1\n    g()\nend\n"),
        &at(22, "cannot call 'g' (context compile) from context any"),
    );
    fails(&with("proc c1() in compile\nend\nproc f()\n    var g: proc() = c1\nend\n"), &at(21, "expected proc(), found proc() in compile"));
}

#[test]
fn types_holding_lifetime_pointers_stay_in_their_lifetime_and_any() {
    let msg = |ctx: &str| format!("a pointer into lifetime compile cannot be used in context {}", ctx);
    fails(&with("proc f(p: nodes@Node) in boot\nend\n"), &at(18, &msg("boot")));
    fails(&with("proc f(x: u64, p: spare@Node) in scratch\nend\n"), &at(18, &msg("scratch")));
    fails(&with("proc f() -> nodes@Node in thread\n    return 0\nend\n"), &at(18, &msg("thread")));
    let asm = with("asm proc f(p: nodes@Node) in irq\n    ret\nend\n");
    assert_eq!(check_mode(&asm, false).err(), Some(at(18, &msg("irq"))));
    assert_eq!(check_mode(&asm, true).err(), Some(at(18, "asm procedures are not allowed in a run program")));
    fails(&with("proc f() in irq\n    var p: nodes@Node\nend\n"), &at(19, &msg("irq")));
    fails(&with("proc f() in boot\n    var n: Node\nend\n"), &at(19, &msg("boot")));
    fails(&with("proc f() in boot\n    var t: [Item; 2]\nend\n"), &at(19, &msg("boot")));
    let keep = |ctx: &str, stmt: &str| with(&format!("static keep: @Node\nproc f() -> u64 in {}\n    {}\n    return 0\nend\n", ctx, stmt));
    ok(&keep("boot", "x = keep.value"));
    ok(&keep("irq", "x = sizeof(nodes@Node) + sizeof(Node) + sizeof(Item) + sizeof([nodes@Node; 2])"));
    fails(&keep("boot", "x = keep.next"), &at(20, &msg("boot")));
    fails(&keep("thread", "x = keep^"), &at(20, &msg("thread")));
    fails(&keep("scratch", "x = keep.next.value"), &at(20, &msg("scratch")));
    assert_eq!(check_mode(&keep("boot", "x = trust nodes@Node 0"), false).err(), Some(at(20, &msg("boot"))));
    let u = |stmt: &str| with(&format!("proc f(i: @Item) -> u64 in boot\n{}\n    return 0\nend\n", stmt));
    ok(&u("    match i\n    case Leaf(v) then return v\n    case Ref, Empty then return 1\n    end\n    if i is Ref then return 2 end"));
    fails(&u("    match i\n    case Ref(n) then return 1\n    case Leaf, Empty then return 2\n    end"), &at(20, &msg("boot")));
    fails(&u("    if i is Ref(n) then return 1 end"), &at(19, &msg("boot")));
    ok(&with(
        "proc id(p: nodes@Node) -> nodes@Node in compile
    return p
end
proc walk(p: nodes@Node) -> nodes@Node
    var q: nodes@Node = p.next
    x = p^.value
    return q
end
proc keep_value() in boot
    var g: proc(nodes@Node) -> nodes@Node in compile = id
    var h: proc(nodes@Node) -> nodes@Node = walk
end
",
    ));
}

#[test]
fn arenas_are_used_only_in_their_lifetime() {
    let msg = "arena nodes can only be used in context compile";
    let f = |ctx: &str, stmt: &str| with(&format!("proc f() -> u64 in {}\n    {}\n    return 0\nend\n", ctx, stmt));
    fails(&f("any", "x = arena.used(nodes)"), &at(19, msg));
    fails(&f("boot", "p = arena.new(nodes)"), &at(19, msg));
    fails(&f("thread", "p = arena.new(nodes, 2)"), &at(19, msg));
    fails(&f("irq", "x = nodes[0].value"), &at(19, msg));
    fails(&f("scratch", "nodes[1].value <- 3"), &at(19, msg));
    fails(&f("compile", "x = words[0]"), &at(19, "arena words can only be used in context scratch"));
    fails(&f("boot", "p = &words[1]"), &at(19, "arena words can only be used in context scratch"));
    fails(&with("const C: u64 = arena.used(nodes)\n"), &at(18, msg));
    fails(&with("static s: u64 = arena.used(nodes)\n"), &at(18, msg));
    fails(&with("const C: u64 = nodes[0].value\n"), &at(18, msg));
    fails(&f("compile", "var b: [u8; arena.used(nodes)]"), &at(19, msg));
    ok(&f("compile", "x = arena.used(nodes) + nodes[3].value + arena.new(nodes, 1).value"));
    ok(&f("scratch", "x = words[3] + arena.used(words) + arena.new(words)^"));
    fails(&f("compile", "x = nodes[4].value"), &at(19, "index 4 is out of range for [Node; 4]"));
    fails(&f("scratch", "var k: secret u64 = 1\n    x = words[k]"), &at(20, "secret values cannot index memory"));
    fails(&f("compile", "x = nodes[true].value"), &at(19, "index must be an integer"));
}

#[test]
fn roots_take_no_initializer_and_stay_in_their_lifetime() {
    let msg = "static head holds pointers into lifetime compile and can only be used in context compile";
    fails(&with("proc f() in boot\n    head <- 0\nend\n"), &at(19, msg));
    fails(&with("proc f() -> bool\n    return head == 0\nend\n"), &at(19, msg));
    fails(&with("proc f() -> u64 in scratch\n    p = &head\n    return 0\nend\n"), &at(19, msg));
    fails(&with("static h2: nodes@Node = 0\n"), &at(18, "a root of lifetime compile takes no initializer"));
    fails(&with("static w2: words@u64 = 0\n"), &at(18, "a root of lifetime scratch takes no initializer"));
    let holder = "record Holder\n    first: nodes@Node\n    count: u64\nend\nstatic holder: Holder\n";
    fails(
        &format!("{}proc f() -> u64 in boot\n    return holder.count\nend\n", with(holder)),
        &at(24, "static holder holds pointers into lifetime compile and can only be used in context compile"),
    );
    let c = ok(&with(
        "static a: u64
static r1: [nodes@Node; 2]
static b: Item
static c: @Node
static w: words@u64
static d: proc(nodes@Node) in compile
proc f() -> u64 in compile
    r1[1] <- head
    b <- Item.Ref(head)
    return a
end
proc g() -> u64 in boot
    var x: u64 = a
    if c != 0 then x <- x + c.value end
    var e: proc(nodes@Node) in compile = d
    return x
end
",
    ));
    let names = |roots: &[usize]| roots.iter().map(|r| c.statics[*r].name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&c.lifetimes[0].roots), ["head", "r1", "b"]);
    assert_eq!(names(&c.lifetimes[1].roots), ["w"]);
}

#[test]
fn arena_reset_runs_in_thread_and_boot() {
    let msg = "arena.reset can only be used in context thread or boot";
    let f = |ctx: &str| with(&format!("proc f() in {}\n    arena.reset(compile)\nend\n", ctx));
    fails(&f("compile"), &at(19, msg));
    fails(&f("any"), &at(19, msg));
    fails(&f("irq"), &at(19, msg));
    fails(&f("scratch"), &at(19, msg));
    ok(&f("thread"));
    let c = ok(&f("boot"));
    assert_eq!(c.arena_ops.values().copied().collect::<Vec<_>>(), [ArenaOp::Reset(0)]);
    ok(&with("proc f() in thread\n    arena.reset(compile)\n    arena.reset(scratch)\nend\n"));
    fails(&with("proc f() in thread\n    x = arena.reset(compile)\nend\n"), &at(19, "a value is needed here, found unit"));
}

#[test]
fn a_type_holds_pointers_into_one_lifetime() {
    fails(&with("record Two\n    a: nodes@Node\n    b: words@u64\nend\n"), &at(18, "type Two holds pointers into two lifetimes"));
    fails(&with("union U2\n    A: nodes@Node\n    B: words@u64\nend\n"), &at(18, "type U2 holds pointers into two lifetimes"));
    fails(
        &with("record Inner\n    a: words@u64\nend\nrecord Outer\n    i: Inner\n    n: [Item; 2]\nend\n"),
        &at(21, "type Outer holds pointers into two lifetimes"),
    );
    fails(
        &with("union U3\n    A: nodes@Node\n    B: words@u64\nend\nrecord R3\n    a: nodes@Node\n    b: [words@u64; 2]\nend\n"),
        &at(22, "type R3 holds pointers into two lifetimes"),
    );
    fails(&with("arena bad : [Node; 2] in scratch\n"), &at(18, "arena bad of lifetime scratch cannot hold pointers into lifetime compile"));
    fails(&with("arena bad : [nodes@Node; 2] in scratch\n"), &at(18, "arena bad of lifetime scratch cannot hold pointers into lifetime compile"));
    fails(&with("arena bad : [[Item; 2]; 2] in fresh\n"), &at(18, "arena bad of lifetime fresh cannot hold pointers into lifetime compile"));
    ok(&with("record P\n    p: @Node\n    q: words@Node\n    f: proc(nodes@Node) in compile\nend\narena fine : [P; 2] in scratch\narena fine2 : [@Item; 2] in fresh\n"));
    ok(&with("record Mixed\n    p: @Node\n    q: nodes@@u64\n    n: Node\nend\n"));
}

#[test]
fn restricted_programs_may_use_arenas() {
    let src = with(
        "proc f(p: nodes@Node) -> u64 in compile
    q = arena.new(nodes)
    if q == 0 then return 0 end
    q.next <- p
    head <- q
    match items[0]
    case Leaf(v) then return v
    case Ref, Empty then
    end
    return nodes[1].value + arena.used(spare)
end
proc g() in thread
    arena.reset(compile)
end
",
    );
    let c = check_mode(&src, true).unwrap_or_else(|e| panic!("{}", e));
    assert_eq!((c.arenas.len(), c.trust_count), (5, 0));
}

#[test]
fn the_seed_names_misused_arenas_and_lifetimes() {
    let f = |stmt: &str| with(&format!("proc take(x: u64)\nend\nproc f(n: u64) -> u64 in compile\n    {}\n    return 0\nend\n", stmt));
    let value = at(21, "arena nodes cannot be used as a value");
    for stmt in ["x = nodes", "p = &nodes", "x = nodes.value", "take(nodes)", "x = nodes^", "nodes <- 0", "nodes(1)"] {
        fails(&f(stmt), &value);
    }
    fails(&with("const C: u64 = nodes\n"), &at(18, "arena nodes cannot be used as a value"));
    ok(&with("proc f(nodes: u64) -> u64\n    return nodes\nend\nproc g() -> u64\n    var nodes: [u64; 2]\n    return nodes[1]\nend\n"));
    fails(&f("p = arena.new(head)"), &at(21, "unknown arena 'head'"));
    fails(&f("x = arena.used(compile)"), &at(21, "unknown arena 'compile'"));
    fails(&f("x = arena.used(n)"), &at(21, "unknown arena 'n'"));
    fails(&with("proc f() in thread\n    arena.reset(nodes)\nend\n"), &at(19, "unknown lifetime 'nodes'"));
    fails(&with("proc f() in thread\n    arena.reset(nowhere)\nend\n"), &at(19, "unknown lifetime 'nowhere'"));
    fails(&with("proc f() in compile\n    arena.reset(nowhere)\nend\n"), &at(19, "unknown lifetime 'nowhere'"));
    fails(&f("arena.free(nodes)"), &at(21, "unknown intrinsic arena.free"));
    fails(&f("arena.free(nodes, 1, 2, 3)"), &at(21, "unknown intrinsic arena.free"));
    fails(&f("p = arena.new(nodes, 1, 2)"), &at(21, "arena.new takes 1 or 2 arguments, 3 given"));
    fails(&f("x = arena.used(nodes, 1)"), &at(21, "arena.used takes 1 arguments, 2 given"));
    fails(&with("proc f() in thread\n    arena.reset(compile, 1)\nend\n"), &at(19, "arena.reset takes 1 arguments, 2 given"));
    fails(&f("p = arena.new(head, 1, 2)"), &at(21, "arena.new takes 1 or 2 arguments, 3 given"));
    fails(&f("p = arena.new(nodes, true)"), &at(21, "the count of arena.new must be an integer"));
    fails(&f("p = arena.new(nodes, &n)"), &at(21, "the count of arena.new must be an integer"));
    fails(&f("var k: secret u64 = 1\n    p = arena.new(nodes, k)"), &at(22, "secret values cannot steer control flow"));
    ok(&with("type Count = u32\nproc f(c: Count, b: u8, s: i32) in compile\n    p = arena.new(nodes, c)\n    q = arena.new(nodes, b)\n    r = arena.new(nodes, s)\n    t = arena.new(nodes, 3)\nend\n"));
    fails(&with("arena z : [u8; 0] in compile\n"), &at(18, "arena z needs at least one element"));
    fails(&with("arena z : [secret u8; 4] in compile\n"), &at(18, "arena z cannot hold secret elements"));
    fails(&with("arena z : [Missing; 4] in compile\n"), &at(18, "unknown type 'Missing'"));
    fails(&with("arena z : [u8; head] in compile\n"), &at(18, "static 'head' cannot be used in a constant"));
    ok(&with("record R\n    s: secret u8\nend\narena z : [R; 1] in compile\narena y : [[secret u8; 2]; 1] in compile\n"));
    fails(&with("proc f(p: foo@u8)\nend\n"), &at(18, "unknown space 'foo'"));
    fails(&with("proc f(p: compile@u8)\nend\n"), &at(18, "unknown space 'compile'"));
    fails(&with("record R\n    p: head@u8\nend\n"), &at(18, "unknown space 'head'"));
    fails(&with("proc f() in nowhere\nend\n"), &at(18, "unknown context 'nowhere'"));
    fails(&with("proc f() in nodes\nend\n"), &at(18, "unknown context 'nodes'"));
    fails(&with("proc f(g: proc() in nowhere)\nend\n"), &at(18, "unknown context 'nowhere'"));
    fails(&with("static s: proc(u64) in later\n"), &at(18, "unknown context 'later'"));
    ok(&with("proc early() in late\nend\nproc g(h: proc() in late)\nend\narena late_a : [u8; 2] in late\n"));
}

#[test]
fn arena_and_lifetime_names_are_global_names() {
    fails(&with("static nodes: u64\n"), &at(18, "'nodes' is already defined at test.tmxl:10"));
    fails(&with("arena head : [u8; 2] in compile\n"), &at(18, "'head' is already defined at test.tmxl:15"));
    fails(&with("proc compile()\nend\n"), &at(18, "'compile' is already defined at test.tmxl:10"));
    fails(&with("arena compile : [u8; 2] in other\n"), &at(18, "'compile' is already defined at test.tmxl:10"));
    fails(&with("arena more : [u8; 2] in nodes\n"), &at(18, "'nodes' is already defined at test.tmxl:10"));
    fails(&with("static scratch: u64\n"), &at(18, "'scratch' is already defined at test.tmxl:14"));
    fails(&with("const scratch: u64 = 1\n"), &at(14, "'scratch' is already defined at test.tmxl:18"));
    fails(&with("arena sys_low : [u8; 2] in x\n"), &at(18, "'sys_low' is already defined at <builtin>:0"));
    fails(&with("arena x : [u8; 2] in kernel_end\n"), &at(18, "'kernel_end' is already defined at <builtin>:0"));
    fails(&with("arena loop1 : [u8; 2] in loop1\n"), &at(18, "'loop1' is already defined at test.tmxl:18"));
    ok(&with("record compile\n    a: u8\nend\nrecord nodes\n    b: u8\nend\narena x : [compile; 2] in y\n"));
}

// ---- code generation ----

const CODE: &str = "record Pair
    a: u64
    b: u32
end
static before : u64
arena pairs : [Pair; 5] in work
static after : u64
static root : pairs@Pair
arena bigs : [[u8; 200]; 3] in work
static roots2 : [pairs@Pair; 3]
proc one() -> pairs@Pair in work
    return arena.new(pairs)
end
proc many(n: u64) -> pairs@Pair in work
    return arena.new(pairs, n)
end
proc big() -> bigs@[u8; 200] in work
    return arena.new(bigs)
end
proc count() -> u64 in work
    return arena.used(pairs)
end
proc clear() in thread
    arena.reset(work)
end
proc kmain(u: u64) -> u64 in boot
    clear()
    return count()
end
";

fn symbol(out: &Output, name: &str) -> usize {
    out.symbols.iter().find(|(n, _)| n == name).map(|(_, v)| *v as usize).unwrap_or_else(|| panic!("no symbol {}", name))
}

/// Pieces of an expected byte sequence: plain bytes, or an instruction ending in a rip displacement to a symbol.
enum P<'a> {
    B(&'a [u8]),
    Rip(&'a [u8], &'a str),
}
use P::*;

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02X}", x)).collect::<Vec<_>>().join(" ")
}

/// The procedure `name`, followed by `next`, consists of exactly the pieces.
fn expect_proc(out: &Output, name: &str, next: &str, pieces: &[P]) {
    let (start, end) = (symbol(out, name), symbol(out, next));
    let mut want: Vec<u8> = Vec::new();
    for p in pieces {
        match p {
            B(b) => want.extend_from_slice(b),
            Rip(prefix, sym) => {
                want.extend_from_slice(prefix);
                let end = start + want.len() + 4;
                want.extend_from_slice(&((symbol(out, sym) as i64 - end as i64) as i32).to_le_bytes());
            }
        }
    }
    assert_eq!(hex(&out.blob[start..end]), hex(&want), "procedure {}", name);
}

const PROLOGUE: &[u8] = &[0x55, 0x48, 0x89, 0xE5];
const RETURN_EPILOGUE: &[u8] = &[0xE9, 0, 0, 0, 0, 0x48, 0x89, 0xEC, 0x5D, 0xC3];

/// `arena.new` after the count is in rax, for an element of `imul` immediate bytes `imul` and the given count.
fn new_sequence<'a>(count: &'a [u8], imul_rcx: &'a [u8], imul_rax: &'a [u8], arena: &'a str, counter: &'a str) -> Vec<P<'a>> {
    vec![
        Rip(&[0x48, 0x8D, 0x0D], counter),
        B(&[0x48, 0xC7, 0xC2]),
        B(count),
        B(&[0x48, 0x2B, 0x11, 0x48, 0x39, 0xD0]),
        B(&[0x0F, 0x87]),
        B(if imul_rcx.len() == 4 { &[0x27, 0, 0, 0] } else { &[0x2D, 0, 0, 0] }),
        B(&[0x48, 0x8B, 0x11, 0x48, 0x01, 0x01]),
        B(imul_rcx),
        B(imul_rax),
        Rip(&[0x48, 0x8D, 0x3D], arena),
        B(&[0x48, 0x01, 0xC7, 0x48, 0x89, 0xFA, 0x31, 0xC0, 0xF3, 0xAA, 0x48, 0x89, 0xD0]),
        B(&[0xE9, 2, 0, 0, 0, 0x31, 0xC0]),
    ]
}

#[test]
fn arena_code_follows_the_contract_sequences() {
    let out = generate_mode(CODE, false);
    let mut one = vec![B(PROLOGUE), B(&[0x48, 0xC7, 0xC0, 1, 0, 0, 0])];
    one.extend(new_sequence(&[5, 0, 0, 0], &[0x48, 0x6B, 0xC8, 12], &[0x48, 0x6B, 0xC2, 12], "pairs", "pairs.used"));
    one.push(B(RETURN_EPILOGUE));
    expect_proc(&out, "one", "many", &one);
    let mut many = vec![B(PROLOGUE), B(&[0x48, 0x8B, 0x45, 0x10])];
    many.extend(new_sequence(&[5, 0, 0, 0], &[0x48, 0x6B, 0xC8, 12], &[0x48, 0x6B, 0xC2, 12], "pairs", "pairs.used"));
    many.push(B(RETURN_EPILOGUE));
    expect_proc(&out, "many", "big", &many);
    let mut big = vec![B(PROLOGUE), B(&[0x48, 0xC7, 0xC0, 1, 0, 0, 0])];
    big.extend(new_sequence(&[3, 0, 0, 0], &[0x48, 0x69, 0xC8, 200, 0, 0, 0], &[0x48, 0x69, 0xC2, 200, 0, 0, 0], "bigs", "bigs.used"));
    big.push(B(RETURN_EPILOGUE));
    expect_proc(&out, "big", "count", &big);
    expect_proc(&out, "count", "clear", &[B(PROLOGUE), Rip(&[0x48, 0x8D, 0x05], "pairs.used"), B(&[0x48, 0x8B, 0x00]), B(RETURN_EPILOGUE)]);
    expect_proc(
        &out,
        "clear",
        "kmain",
        &[
            B(PROLOGUE),
            Rip(&[0x48, 0x8D, 0x3D], "root"),
            B(&[0x48, 0xC7, 0xC1, 8, 0, 0, 0, 0x31, 0xC0, 0xF3, 0xAA]),
            Rip(&[0x48, 0x8D, 0x3D], "roots2"),
            B(&[0x48, 0xC7, 0xC1, 24, 0, 0, 0, 0x31, 0xC0, 0xF3, 0xAA]),
            Rip(&[0x48, 0x8D, 0x05], "pairs.used"),
            B(&[0x48, 0xC7, 0x00, 0, 0, 0, 0]),
            Rip(&[0x48, 0x8D, 0x05], "bigs.used"),
            B(&[0x48, 0xC7, 0x00, 0, 0, 0, 0]),
            B(&[0x48, 0x89, 0xEC, 0x5D, 0xC3]),
        ],
    );
    let listing: Vec<&str> = out.listing.lines().map(|l| if l.starts_with("--") { l } else { &l[10..] }).collect();
    let at = listing.iter().position(|l| *l == "-- proc many").unwrap();
    assert_eq!(
        listing[at + 1..at + 23],
        [
            "push rbp",
            "mov rbp, rsp",
            "mov rax, [rbp+0x10]",
            "lea rcx, [rip]",
            "mov rdx, 5",
            "sub rdx, [rcx]",
            "cmp rax, rdx",
            "ja $+6",
            "mov rdx, [rcx]",
            "add [rcx], rax",
            "imul rcx, rax, 0xC",
            "imul rax, rdx, 0xC",
            "lea rdi, [rip]",
            "add rdi, rax",
            "mov rdx, rdi",
            "xor eax, eax",
            "rep stosb",
            "mov rax, rdx",
            "jmp $+5",
            "xor eax, eax",
            "jmp $+5",
            "mov rsp, rbp",
        ]
    );
    // The sequences address the arena statics by name, so the sandbox adds no check to them.
    assert_eq!(hex(&generate_mode(CODE, true).blob), hex(&out.blob));
}

#[test]
fn arena_statics_sit_at_the_declaration_in_static_order() {
    let out = generate_mode(CODE, false);
    let names = ["before", "pairs.used", "pairs", "after", "root", "bigs.used", "bigs", "roots2"];
    let offsets: Vec<usize> = names.iter().map(|n| symbol(&out, n)).collect();
    let base = offsets[0];
    assert_eq!(offsets.iter().map(|o| o - base).collect::<Vec<_>>(), [0, 8, 16, 80, 88, 96, 104, 704]);
    assert!(base >= out.blob.len(), "arena statics lie in the bss");
    let order: Vec<&str> = out.symbols.iter().map(|(n, _)| n.as_str()).filter(|n| names.contains(n)).collect();
    assert_eq!(order, names);
    let mut id = 0;
    let mut prog = parse_source("static a1: u64\narena ar : [u8; 3] in life\n", "a.tmxl", &mut id).unwrap();
    prog.merge(parse_source("static b1: u64\narena br : [u8; 2] in life\nproc f() in life\nend\n", "b.tmxl", &mut id).unwrap());
    let c = check_with(&prog, Path::new("."), false, false).unwrap();
    let statics: Vec<&str> = c.statics.iter().map(|s| s.name.as_str()).take(6).collect();
    assert_eq!(statics, ["a1", "ar.used", "ar", "b1", "br.used", "br"]);
    assert_eq!(c.lifetimes[0].arenas, [0, 1]);
}

#[test]
fn accesses_through_arena_pointers_compile_like_mem_accesses() {
    let src = "arena words : [u32; 8] in job
static plain : [u32; 8]
proc load_a(p: words@u32, i: u64) -> u32 in job
    p[i] <- p^ + 1
    return p[2]
end
proc load_m(p: @u32, i: u64) -> u32 in job
    p[i] <- p^ + 1
    return p[2]
end
proc elem_a(i: u64) -> u32 in job
    words[i] <- 3
    return words[1]
end
proc elem_s(i: u64) -> u32 in job
    plain[i] <- 3
    return plain[1]
end
proc kmain(u: u64) -> u64 in boot
    return 0
end
";
    for restricted in [false, true] {
        let out = generate_mode(src, restricted);
        let proc_lines = |name: &str| -> Vec<String> {
            let lines: Vec<&str> = out.listing.lines().collect();
            let at = lines.iter().position(|l| *l == format!("-- proc {}", name)).unwrap();
            lines[at + 1..].iter().take_while(|l| !l.starts_with("-- ")).map(|l| l[10..].to_string()).collect()
        };
        assert_eq!(proc_lines("load_a"), proc_lines("load_m"), "restricted: {}", restricted);
        // The index blocks differ only in the line they name.
        let no_line = |v: Vec<String>| -> Vec<String> { v.into_iter().filter(|l| !l.starts_with("mov ecx, ")).collect() };
        assert_eq!(no_line(proc_lines("elem_a")), no_line(proc_lines("elem_s")), "restricted: {}", restricted);
        assert_eq!(proc_lines("load_a").iter().filter(|l| *l == "call [rcx]").count(), restricted as usize);
        // One call for the index check of words[i], one more for the sandbox trap.
        assert_eq!(proc_lines("elem_a").iter().filter(|l| *l == "call [rcx]").count(), 1 + restricted as usize);
    }
}

// ---- programs run on the host ----

#[test]
fn allocation_takes_zeroed_elements_until_the_arena_is_full() {
    let src = "record Pair
    a: u64
    b: u32
end
type Count = u64
arena pairs : [Pair; 5] in work
proc run() -> u64 in work
    p = arena.new(pairs)
    p.a <- 77
    var c: Count = 3
    q = arena.new(pairs, c)
    r = arena.new(pairs, 2)
    used_after_fail = arena.used(pairs)
    var minus: i32 = -1
    m = arena.new(pairs, minus)
    s = arena.new(pairs, 1 as u8)
    t = arena.new(pairs)
    z = arena.new(pairs, 0)
    var ok: u64 = 0
    if p != 0 and trust u64 p == trust u64 &pairs[0] and pairs[0].a == 77 then ok <- ok + 1 end
    if trust u64 q == trust u64 &pairs[1] then ok <- ok + 1 end
    if r == 0 and used_after_fail == 4 then ok <- ok + 1 end
    if m == 0 then ok <- ok + 1 end
    if trust u64 s == trust u64 &pairs[4] then ok <- ok + 1 end
    if t == 0 and arena.used(pairs) == 5 then ok <- ok + 1 end
    if trust u64 z == trust u64 &pairs[4] + sizeof(Pair) then ok <- ok + 1 end
    q[2].b <- 7
    if pairs[3].b == 7 and pairs[3].a == 0 then ok <- ok + 1 end
    return ok
end
proc kmain(u: u64) -> u64 in boot
    return run()
end
";
    assert_eq!(run_program(src), 8);
}

const RESET_PROGRAM: &str = "record Cell
    v: u64
    next: cells@Cell
end
record Roots
    tag: u64
    c: cells@Cell
end
arena cells : [Cell; 3] in pass
arena counts : [u32; 8] in pass
static first : cells@Cell
static table : [cells@Cell; 2]
static roots : Roots
static plain : u64

proc fill(base: u64) -> u64 in pass
    var made: u64 = 0
    loop
        c = arena.new(cells)
        if c == 0 then break end
        if c.v != 0 or c.next != 0 then return 1000 end
        c.v <- base + made
        c.next <- first
        first <- c
        made <- made + 1
    end
    table[0] <- first
    table[1] <- first.next
    roots.tag <- 0xAB
    roots.c <- first
    w = arena.new(counts, 8)
    for i in 0 .. 8 do
        if w[i] != 0 then return 2000 end
        w[i] <- 0xFFFFFFFF
    end
    return made
end

proc sum() -> u64 in pass
    var s: u64 = 0
    var c = first
    while c != 0 do
        s <- s + c.v
        c <- c.next
    end
    return s
end

proc cleared() -> bool in pass
    return first == 0 and table[0] == 0 and table[1] == 0 and roots.tag == 0 and roots.c == 0 and arena.used(cells) == 0 and arena.used(counts) == 0
end

proc restart() in thread
    arena.reset(pass)
end

proc kmain(u: u64) -> u64 in boot
    plain <- 5
    a = fill(10)
    s1 = sum()
    restart()
    ok = cleared()
    b = fill(20)
    s2 = sum()
    arena.reset(pass)
    return a * 100000000 + s1 * 1000000 + ok as u64 * 100000 + b * 10000 + s2 * 10 + plain
end
";

#[test]
fn reset_clears_the_roots_and_reallocation_is_zeroed_again() {
    assert_eq!(run_program(RESET_PROGRAM), 3 * 100000000 + 33 * 1000000 + 100000 + 3 * 10000 + 63 * 10 + 5);
}

#[test]
fn elements_are_places_and_arena_pointers_go_to_mem_parameters() {
    let src = "record Item
    key: u64
    val: u32
end
arena items : [Item; 4] in build
proc bump(p: @u32)
    p^ <- p^ + 1
end
proc total(p: @Item) -> u64
    return p.key + p.val as u64
end
proc work() -> u64 in build
    first = arena.new(items, 4)
    items[0].key <- 5
    items[1].key <- 6
    items[2].val <- 7
    p = &items[3]
    p.key <- 8
    v = &items[2].val
    v^ <- v^ + 10
    bump(&items[2].val)
    bump(v)
    var s: u64 = 0
    for i in 0 .. 4 do s <- s + total(&items[i]) end
    return s + first[3].key * 100 + (trust u64 p - trust u64 first) * 1000
end
proc kmain(u: u64) -> u64 in boot
    return work()
end
";
    assert_eq!(run_program(src), 38 + 800 + 36000);
    assert_eq!(ok(src).arena_escapes, 3);
}

#[test]
fn match_and_is_work_through_arena_pointers() {
    let src = "union Shape
    Circle: u64
    Square: u64
    Empty
end
arena shapes : [Shape; 4] in geo
proc area(s: shapes@Shape) -> u64 in geo
    match s
    case Circle(r) then return 3 * r * r
    case Square(w) then return w * w
    case Empty then return 0
    end
    return 99
end
proc run() -> u64 in geo
    a = arena.new(shapes)
    a^ <- Shape.Circle(2)
    b = arena.new(shapes)
    b^ <- Shape.Square(5)
    c = arena.new(shapes)
    shapes[3] <- Shape.Empty
    var n: u64 = area(a) + area(b) + area(c)
    if b is Square(w) then n <- n + w * 100 end
    if c is Circle then n <- n + 1000 end
    if shapes[3] is Empty then n <- n + 10000 end
    match shapes[1]
    case Square(w) then n <- n + w * 100000
    case Circle, Empty then
    end
    return n
end
proc kmain(u: u64) -> u64 in boot
    return run()
end
";
    assert_eq!(run_program(src), 12 + 25 + 500 + 1000 + 10000 + 500000);
    assert_eq!(host::run(&generate_mode(src, true)).unwrap_or_else(|e| panic!("{}", e)), 511537);
}

const SANDBOXED: &str = "record Node
    v: u64
    next: pool@Node
end
arena pool : [Node; 8] in job
arena buf : [u8; 32] in job
static top : pool@Node
proc push(v: u64) in job
    n = arena.new(pool)
    if n == 0 then return end
    n.v <- v
    n.next <- top
    top <- n
end
proc run() -> u64 in job
    for i in 1 .. 11 do push(i) end
    var s: u64 = 0
    var p = top
    while p != 0 do
        s <- s + p.v
        p <- p.next
    end
    b = arena.new(buf, 16)
    mem.set(b, 3, 16)
    mem.copy(&buf[16], b, 16)
    return s * 1000 + buf[31] as u64 * 10 + arena.used(buf) + pool[7].v * 0
end
proc kmain(u: u64) -> u64 in boot
    a = run()
    arena.reset(job)
    return a
end
";

/// Whether `[start, end)` holds a `lea rcx, [rip + d]` to `sys_low`, the start of every sandbox check.
fn checks_in(out: &Output, start: usize, end: usize) -> usize {
    let low = symbol(out, "sys_low") as i64;
    (start..end - 7)
        .filter(|&at| {
            out.blob[at..at + 3] == [0x48, 0x8D, 0x0D]
                && at as i64 + 7 + i32::from_le_bytes(out.blob[at + 3..at + 7].try_into().unwrap()) as i64 == low
        })
        .count()
}

#[test]
fn a_restricted_program_runs_arenas_with_the_sandbox_checks() {
    assert_eq!(run_program(SANDBOXED), 36 * 1000 + 30 + 16);
    let mut id = 0;
    let prog = parse_source(SANDBOXED, "test.tmxl", &mut id).unwrap();
    let c = check_with(&prog, Path::new("."), false, true).unwrap_or_else(|e| panic!("{}", e));
    let out = generate(&c, 0, 0, EntryKind::Host, true).unwrap_or_else(|e| panic!("{}", e));
    assert_eq!(host::run(&out).unwrap_or_else(|e| panic!("{}", e)), 36046);
    assert_eq!(checks_in(&out, symbol(&out, "push"), symbol(&out, "run")), 2, "n.v and n.next are checked");
    assert!(checks_in(&out, symbol(&out, "run"), symbol(&out, "kmain")) >= 5, "p.v, p.next, both ranges and buf[31] are checked");
    assert_eq!(checks_in(&out, symbol(&out, "kmain"), out.text_size), 0, "the reset needs no check");
}
