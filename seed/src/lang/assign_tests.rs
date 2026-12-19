//! Compound assignment and labelled loops (M105): tokens, syntax, the checker's rules and programs run on the host.

use super::ast::*;
use super::host_tests::run_program;
use super::lexer::{Tok, lex};
use super::parse_source;
use super::sema_tests::{fails, ok};

fn run(body: &str) -> u64 {
    run_program(&format!("proc kmain(unused: u64) -> u64 in boot\n{}\nend\n", body))
}

fn puncts(src: &str) -> Vec<String> {
    lex(src)
        .unwrap()
        .into_iter()
        .filter_map(|t| match t.tok {
            Tok::Punct(p) => Some(p.to_string()),
            Tok::Kw(k) => Some(k.name().to_string()),
            _ => None,
        })
        .collect()
}

fn body(src: &str) -> Vec<Stmt> {
    let mut id = 0;
    let prog = parse_source(src, "test.tmxl", &mut id).unwrap_or_else(|e| panic!("{}", e));
    match &prog.procs[0].body {
        ProcBody::Code(stmts) => stmts.clone(),
        ProcBody::Asm(_) => panic!("asm"),
    }
}

fn parse_err(src: &str) -> String {
    let mut id = 0;
    match parse_source(src, "test.tmxl", &mut id) {
        Ok(_) => panic!("expected a parse error for {:?}", src),
        Err(e) => e,
    }
}

#[test]
fn compound_tokens_take_the_longest_match() {
    assert_eq!(puncts("a <<= b >>= c"), ["<<=", ">>="]);
    assert_eq!(puncts("a += b -= c *= d /= e %= f &= g |= h"), ["+=", "-=", "*=", "/=", "%=", "&=", "|="]);
    assert_eq!(puncts("a <- b << c <= d >> e >= f"), ["<-", "<<", "<=", ">>", ">="]);
    assert_eq!(puncts("a xor= b"), ["xor="]);
    assert_eq!(puncts("a xor b"), ["xor"]);
    assert_eq!(puncts("a xor == b"), ["xor", "=="]);
    assert_eq!(puncts("a xor==b"), ["xor", "=="]);
    assert_eq!(puncts("a xor =b"), ["xor", "="]);
    assert_eq!(puncts("a+-b"), ["+", "-"]);
    assert_eq!(puncts("x = -1"), ["=", "-"]);
}

#[test]
fn compound_assignments_and_labels_parse() {
    let ops = [
        ("+=", BinOp::Add),
        ("-=", BinOp::Sub),
        ("*=", BinOp::Mul),
        ("/=", BinOp::Div),
        ("%=", BinOp::Rem),
        ("&=", BinOp::BitAnd),
        ("|=", BinOp::BitOr),
        ("xor=", BinOp::BitXor),
        ("<<=", BinOp::Shl),
        (">>=", BinOp::Shr),
    ];
    for (tok, op) in ops {
        let stmts = body(&format!("proc f(p: @u64)\n    p[1] {} 3 + 4\nend\n", tok));
        match &stmts[0].kind {
            StmtKind::Assign { target, value, op: Some(o) } => {
                assert_eq!(*o, op);
                assert!(matches!(target.kind, ExprKind::Index(..)));
                assert!(matches!(value.kind, ExprKind::Binary(BinOp::Add, ..)));
            }
            k => panic!("{} parsed as {:?}", tok, k),
        }
    }
    let stmts = body("proc f(a: u64)\n    var x: u64 = 0\n    x <- a\nend\n");
    assert!(matches!(stmts[1].kind, StmtKind::Assign { op: None, .. }));
    let src = "proc f(n: u64)\n    outer: for i in 0 .. n do\n        inner: while true do\n            break outer\n            continue inner\n        end\n        spin: loop\n            break\n        end\n        continue\n    end\nend\n";
    let stmts = body(src);
    let StmtKind::For { label: Some(l), body: inner, .. } = &stmts[0].kind else { panic!("for") };
    assert_eq!(l, "outer");
    let StmtKind::While { label: Some(w), body: wb, .. } = &inner[0].kind else { panic!("while") };
    assert_eq!(w, "inner");
    assert!(matches!(&wb[0].kind, StmtKind::Break(Some(n)) if n == "outer"));
    assert!(matches!(&wb[1].kind, StmtKind::Continue(Some(n)) if n == "inner"));
    let StmtKind::Loop { label: Some(s), body: lb, .. } = &inner[1].kind else { panic!("loop") };
    assert_eq!(s, "spin");
    assert!(matches!(lb[0].kind, StmtKind::Break(None)));
    assert!(matches!(inner[2].kind, StmtKind::Continue(None)));
    assert!(parse_err("proc f()\n    x: var y: u64 = 1\nend\n").contains("test.tmxl:2: a label stands before while, loop or for"));
    assert!(parse_err("proc f()\n    x: if true then end\nend\n").contains("a label stands before while, loop or for"));
    assert!(parse_err("proc f()\n    loop\n        break 3\n    end\nend\n").contains("unexpected number 3 after statement"));
    assert!(parse_err("proc f(a: @u64)\n    a^ += \nend\n").contains("expected an expression"));
}

#[test]
fn compound_targets_follow_the_rules_of_assignment() {
    let k = "proc kmain(u: u64) in boot\nend\n";
    ok(&format!("static n: u64\nrecord R\n    a: u8\n    b: u16be\nend\nproc f(p: @R, q: mmio@u32, r: port@u8, s: secret@u8)\n    var x: u64 = 1\n    x += 2\n    n *= x\n    p.a -= 1\n    p.b |= 0x100\n    q^ &= 0xFF\n    r^ xor= 1\n    s[0] += 1\n    var f: f64 = 1.0\n    f /= 3.0\n    var g: f32 = 2.0\n    g -= 0.5\n    x <<= p.a\n    x >>= 1 as u8\nend\n{}", k));
    fails(&format!("proc f()\n    x = 1\n    x += 1\nend\n{}", k), "'x' was bound with '=' and cannot change; declare it with var");
    fails(&format!("proc f(a: u64)\n    a += 1\nend\n{}", k), "parameter 'a' cannot be assigned");
    fails(&format!("const C: u64 = 1\nproc f()\n    C += 1\nend\n{}", k), "'C' is not assignable");
    fails(&format!("proc f()\n    var b = true\n    b += true\nend\n{}", k), "+ needs two integers of the same type, found bool and bool");
    fails(&format!("proc f()\n    var b = true\n    b xor= false\nend\n{}", k), "xor needs two integers of the same type, found bool and bool");
    fails(&format!("proc f(p: @u8, n: u64)\n    var q = p\n    q += n\nend\n{}", k), "+ needs two integers of the same type, found @u8 and u64");
    fails(&format!("proc f(p: @u8)\n    var q = p\n    q += 1\nend\n{}", k), "integer literals become pointers only in static and constant initializers; use trust");
    fails(&format!("proc f()\n    var s = \"ab\"\n    s += 1\nend\n{}", k), "+ needs two integers of the same type, found str and u64");
    fails(&format!("record R\n    a: u64\nend\nproc f()\n    var r: R\n    r += 1\nend\n{}", k), "records and arrays cannot be assigned as a whole");
    fails(&format!("proc f()\n    var x: u32 = 1\n    var y: u64 = 2\n    x += y\nend\n{}", k), "+ needs two integers of the same type, found u32 and u64");
    fails(&format!("proc f()\n    var x: f64 = 1.0\n    x %= 2.0\nend\n{}", k), "% needs integers; the remainder of floating-point values is math_fmod in /lib/math.tmxl");
    fails(&format!("proc f()\n    var x: f64 = 1.0\n    x &= 2.0\nend\n{}", k), "& needs integers, found f64");
    fails(&format!("proc f()\n    var x: f32 = 1.0\n    x <<= 2\nend\n{}", k), "shifts need integer operands");
    fails(&format!("proc f(k: secret u64)\n    var x: u64 = 9\n    x /= k\nend\n{}", k), "division by or of a secret value is not constant-time");
    fails(&format!("proc f(k: secret u64)\n    var x = k\n    x %= 3\nend\n{}", k), "division by or of a secret value is not constant-time");
    fails(&format!("proc f(p: phys@u64)\n    p^ += 1\nend\n{}", k), "phys@ addresses cannot be dereferenced; map them first");
    fails(&format!("proc f(p: port@u64)\n    p^ += 1\nend\n{}", k), "port@ accesses must be u8, u16 or u32, found u64");
    fails(&format!("static m: u64 shared\nproc f()\n    m += 1\nend\n{}", k), "test.tmxl:3: shared static 'm' is used only through its address, as in atomic.add(&m, 1)");
    fails(&format!("proc f()\n    var x: u64 = 1\n    x += y\nend\n{}", k), "unknown name 'y'");
    // A secret operand makes the result secret; storing it into a plain place is counted like `x <- x + s`.
    let c = ok(&format!("proc f(s: secret u64)\n    var x: u64 = 1\n    x += s\nend\n{}", k));
    assert_eq!(c.secret_stores, 1);
}

#[test]
fn labels_name_the_loop_they_leave() {
    let k = "proc kmain(u: u64) in boot\nend\n";
    ok(&format!("proc f(n: u64)\n    a: while true do\n        b: for i in 0 .. n do\n            c: loop\n                break a\n            end\n            continue b\n        end\n    end\n    a: loop\n        break a\n    end\nend\n{}", k));
    fails(&format!("proc f()\n    loop\n        break outer\n    end\nend\n{}", k), "test.tmxl:3: unknown loop label 'outer'");
    fails(&format!("proc f()\n    break outer\nend\n{}", k), "unknown loop label 'outer'");
    fails(&format!("proc f()\n    a: loop\n        a: loop\n            break\n        end\n    end\nend\n{}", k), "test.tmxl:3: loop label 'a' is already used by an enclosing loop");
    fails(&format!("proc f()\n    a: loop\n        break\n    end\n    loop\n        continue a\n    end\nend\n{}", k), "unknown loop label 'a'");
    fails(&format!("proc f()\n    break\nend\n{}", k), "break and continue need an enclosing loop");
    // Labels live in their own name space: a local may carry the same name.
    ok(&format!("proc f()\n    var a: u64 = 0\n    a: loop\n        a += 1\n        if a == 3 then break a end\n    end\nend\n{}", k));
    let lock = "proc lock_take(m: @u64) in any\nend\nproc lock_give(m: @u64) in any\nend\nstatic m: u64 shared\n";
    fails(&format!("{}proc f()\n    outer: loop\n        locked m do\n            loop\n                break outer\n            end\n        end\n    end\nend\n{}", lock, k), "break and continue cannot leave locked m; the lock would stay taken");
    ok(&format!("{}proc f()\n    loop\n        locked m do\n            inner: loop\n                break inner\n            end\n        end\n        break\n    end\nend\n{}", lock, k));
}

#[test]
fn compound_assignments_run() {
    assert_eq!(run("var x: u8 = 100\n x += 200\n return x as u64"), 44);
    assert_eq!(run("var x: u8 = 3\n x -= 5\n return x as u64"), 254);
    assert_eq!(run("var x: i32 = -7\n x /= 2\n return (x == -3) as u64"), 1);
    assert_eq!(run("var x: i32 = -7\n x %= 2\n return (x == -1) as u64"), 1);
    assert_eq!(run("var x: i64 = -64\n x >>= 3 as u8\n return (x == -8) as u64"), 1);
    assert_eq!(run("var x: u16 = 1\n var s: u8 = 15\n x <<= s\n x <<= s\n return x as u64"), 0);
    assert_eq!(run("var x: u64 = 0xF0\n x &= 0x3C\n x |= 0x101\n x xor= 0x10\n x *= 3\n return x"), (((0xF0u64 & 0x3C) | 0x101) ^ 0x10) * 3);
    assert_eq!(run("var f: f64 = 1.5\n f += 2.25\n f *= 2.0\n f -= 0.5\n f /= 2.0\n return (f == 3.5) as u64"), 1);
    assert_eq!(run("var g: f32 = 0.5\n g += 0.25\n g *= 4.0\n return (g == 3.0) as u64"), 1);
    let src = "record H\n    len: u16be\n    seq: u32be\nend\nstatic h: H\nproc kmain(u: u64) -> u64 in boot\n    h.len <- 0x1234\n    h.len += 0x0101\n    h.seq <- 0xFFFFFFFE\n    h.seq += 3\n    p = &h.len\n    q = trust @u8 p\n    return h.len as u64 * 0x100000000 + h.seq as u64 + (q[0] as u64 << 56)\nend\n";
    assert_eq!(run_program(src), 0x1335 * 0x100000000 + 1 + (0x13 << 56));
    let src = "static calls: u64\nstatic a: [u64; 4]\nproc f() -> u64\n    calls += 1\n    return 2\nend\nproc kmain(u: u64) -> u64 in boot\n    a[f()] += 5\n    a[f()] *= 3\n    return calls * 100 + a[2]\nend\n";
    assert_eq!(run_program(src), 215);
    let src = "record R\n    a: u8\n    b: u32\nend\nproc bump(p: @R, by: u32)\n    p.b += by\n    p.a -= 1\nend\nproc kmain(u: u64) -> u64 in boot\n    var r: R\n    bump(&r, 7)\n    bump(&r, 8)\n    return r.b as u64 * 1000 + r.a as u64\nend\n";
    assert_eq!(run_program(src), 15254);
    assert_eq!(run("var s: secret u64 = 5\n var x: u64 = 1\n x += s\n return x"), 6);
}

#[test]
fn labelled_break_and_continue_run() {
    let src = "proc kmain(u: u64) -> u64 in boot
    var hits: u64 = 0
    outer: for i in 0 .. 10 do
        for j in 0 .. 10 do
            if j == 3 then continue outer end
            if i == 4 then break outer end
            hits += 1
        end
    end
    var n: u64 = 0
    var w: u64 = 0
    rows: while w < 5 do
        w += 1
        var k: u64 = 0
        loop
            k += 1
            if k > 3 then continue rows end
            if w == 4 then break rows end
            n += 10
        end
    end
    var spins: u64 = 0
    spin: loop
        spins += 1
        inner: loop
            if spins < 6 then continue spin end
            break spin
        end
    end
    return hits * 10000 + n * 10 + w * 1000 + spins
end
";
    assert_eq!(run_program(src), 12 * 10000 + 90 * 10 + 4 * 1000 + 6);
}
