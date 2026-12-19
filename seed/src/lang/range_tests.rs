//! Ranges and case analysis (M106): `..=`, `for` with `by` and `reverse`, `match` on integers and bools, the checker's rules and programs run on the host.

use super::ast::*;
use super::host_tests::{generate_mode, run_program};
use super::lexer::{Tok, lex};
use super::parse_source;
use super::sema_tests::{fails, ok};

const K: &str = "proc kmain(u: u64) in boot\nend\n";

fn run(body: &str) -> u64 {
    run_program(&format!("proc kmain(unused: u64) -> u64 in boot\n{}\nend\n", body))
}

fn puncts(src: &str) -> Vec<String> {
    lex(src)
        .unwrap()
        .into_iter()
        .filter_map(|t| match t.tok {
            Tok::Punct(p) => Some(p.to_string()),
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
fn the_inclusive_range_is_one_token() {
    assert_eq!(puncts("0 ..= 5"), ["..="]);
    assert_eq!(puncts("0..=5"), ["..="]);
    assert_eq!(puncts("0 .. 5"), [".."]);
    assert_eq!(puncts("0 .. =5"), ["..", "="]);
    assert_eq!(puncts("a ..== b"), ["..=", "="]);
}

#[test]
fn ranges_steps_and_case_items_parse() {
    let forms = [
        ("0 .. n", false, None, false),
        ("0 ..= n", true, None, false),
        ("0 .. n by 2", false, Some(2), false),
        ("0 ..= n by 3 reverse", true, Some(3), true),
        ("0 .. n reverse", false, None, true),
    ];
    for (range, incl, by, rev) in forms {
        let stmts = body(&format!("proc f(n: u64)\n    for i in {} do\n    end\nend\n", range));
        let StmtKind::For { inclusive, step, reverse, .. } = &stmts[0].kind else { panic!("for") };
        assert_eq!((*inclusive, *reverse), (incl, rev), "{}", range);
        assert_eq!(step.as_ref().map(|e| matches!(e.kind, ExprKind::Int(v) if Some(v) == by)), by.map(|_| true), "{}", range);
    }
    // A name `by` or `reverse` stays a name where an expression is expected.
    let stmts = body("proc f(by: u64, reverse: u64)\n    for i in reverse .. by by by reverse do\n    end\nend\n");
    let StmtKind::For { from, to, step: Some(st), reverse: true, .. } = &stmts[0].kind else { panic!("for") };
    assert!(matches!(&from.kind, ExprKind::Name(n) if n == "reverse"));
    assert!(matches!(&to.kind, ExprKind::Name(n) if n == "by"));
    assert!(matches!(&st.kind, ExprKind::Name(n) if n == "by"));
    assert!(parse_err("proc f()\n    for i in 0 .. 5 reverse by 2 do\n    end\nend\n").contains("test.tmxl:2: expected 'do', found 'by'"));
    assert!(parse_err("proc f()\n    for i in 0 ..< 5 do\n    end\nend\n").contains("expected an expression, found '<'"));
    assert!(parse_err("proc f()\n    for i in 0 = 5 do\n    end\nend\n").contains("expected '..', found '='"));
    let stmts = body("proc f(x: u8)\n    match x\n    case 1, 3 .. 5, 'a' ..= 'z' then\n    case Foo(b) then\n    else\n    end\nend\n");
    let StmtKind::Match { arms, .. } = &stmts[0].kind else { panic!("match") };
    let shape: Vec<(bool, bool)> = arms[0].items.iter().map(|i| (i.hi.is_some(), i.inclusive)).collect();
    assert_eq!(shape, [(false, false), (true, false), (true, true)]);
    assert!(matches!(&arms[1].items[..], [CaseItem { lo: Expr { kind: ExprKind::Name(n), .. }, hi: None, .. }] if n == "Foo"));
    assert_eq!(arms[1].bind.as_deref(), Some("b"));
    let arm = |text: &str| parse_err(&format!("proc f(s: u8)\n    match s\n    {}\n    end\nend\n", text));
    assert!(arm("case 1, A(x) then").contains("test.tmxl:3: a binding needs a single case"));
    assert!(arm("case 1 .. then").contains("expected an expression, found 'then'"));
    assert!(arm("case 1 ..= 2 .. 3 then").contains("expected 'then', found '..'"));
}

#[test]
fn for_steps_are_constants_above_zero() {
    ok(&format!("proc f(n: u64)\n    for i in 0 ..= n by 2 reverse do\n    end\n    for j in -5 as i32 .. 5 by 5 do\n    end\nend\n{}", K));
    fails(&format!("proc f(n: u64)\n    for i in 0 .. 10 by n do\n    end\nend\n{}", K), "test.tmxl:2: for step must be a constant above 0");
    fails(&format!("proc f()\n    for i in 0 .. 10 by 0 do\n    end\nend\n{}", K), "test.tmxl:2: for step must be a constant above 0");
    fails(&format!("proc f()\n    for i in 0 as i32 .. 10 by -1 do\n    end\nend\n{}", K), "for step must be a constant above 0");
    fails(&format!("proc f()\n    for i in 0 .. 10 by 1 as u32 do\n    end\nend\n{}", K), "expected u64, found u32");
    fails(&format!("proc f()\n    for i in 0 as u8 ..= 255 by 256 do\n    end\nend\n{}", K), "literal 256 does not fit u8");
    fails(&format!("proc f(s: secret u64)\n    for i in 0 ..= s do\n    end\nend\n{}", K), "secret values cannot bound a loop");
    // A counter of ..= stops at a constant, so it stays below the constant plus one.
    let c = ok(&format!("static a: [u64; 4]\nproc f()\n    for i in 0 ..= 3 by 2 reverse do\n        a[i] <- 1\n    end\nend\n{}", K));
    assert_eq!((c.index_proven, c.index_checks.len()), (1, 0));
    let c = ok(&format!("static a: [u64; 4]\nproc f()\n    for i in 0 ..= 4 do\n        a[i] <- 1\n    end\nend\n{}", K));
    assert_eq!((c.index_proven, c.index_checks.len()), (0, 1));
}

#[test]
fn value_matches_cover_every_value_once() {
    let m = |ty: &str, arms: &str| format!("proc f(x: {})\n    match x\n{}    end\nend\n{}", ty, arms, K);
    ok(&m("u8", "    case 0 ..= 127 then\n    case 128 .. 255, 255 then\n"));
    ok(&m("bool", "    case true then\n    case false then\n"));
    ok(&m("u64", "    case 0 ..= 0xFFFFFFFFFFFFFFFF then\n"));
    ok(&m("i64", "    case -0x8000000000000000 ..= -1 then\n    case 0 then\n    case 1 ..= 0x7FFFFFFFFFFFFFFF then\n"));
    ok(&m("u32", "    case 1, 2, 3 then\n    else\n"));
    fails(&m("u8", "    case 0 ..= 6 then\n    case 8 ..= 255 then\n"), "test.tmxl:2: match does not cover 7");
    fails(&m("u8", "    case 1 ..= 255 then\n"), "match does not cover 0");
    fails(&m("u8", "    case 0 .. 255 then\n"), "match does not cover 255");
    fails(&m("i32", "    case -10 ..= 10 then\n"), "match does not cover -2147483648");
    fails(&m("i32", "    case -0x7FFFFFFF - 1 ..= -2 then\n    case 0 ..= 0x7FFFFFFF then\n"), "match does not cover -1");
    fails(&m("i64", "    case -0x8000000000000000 ..= 0 then\n"), "match does not cover 1");
    fails(&m("u64", "    case 0 .. 0xFFFFFFFFFFFFFFFF then\n"), "match does not cover 18446744073709551615");
    fails(&m("bool", "    case true then\n"), "match does not cover false");
    fails(&m("bool", "    case false, true then\n    else\n"), "test.tmxl:2: else is unreachable: every value is covered");
    fails(&m("u8", "    case 0 ..= 255 then\n    else\n"), "else is unreachable: every value is covered");
    fails(&m("bool", "    case true then\n    case true then\n    else\n"), "test.tmxl:4: value true is matched twice");
    fails(&m("u8", "    case 1 ..= 5 then\n    case 5 then\n    else\n"), "test.tmxl:4: value 5 is matched twice");
    fails(&m("u8", "    case 10 ..= 20 then\n    case 1 ..= 15 then\n    case 3 then\n    else\n"), "test.tmxl:5: value 3 is matched twice");
    fails(&m("u8", "    case 1, 1 then\n    else\n"), "test.tmxl:3: value 1 is matched twice");
    fails(&m("i32", "    case -3 ..= 3, -1 then\n    else\n"), "value -1 is matched twice");
    fails(&m("u8", "    case 5 .. 5 then\n    else\n"), "test.tmxl:3: empty range 5 .. 5");
    fails(&m("u8", "    case 6 ..= 5 then\n    else\n"), "empty range 6 ..= 5");
    fails(&m("i32", "    case 2 ..= -2 then\n    else\n"), "empty range 2 ..= -2");
    fails(&m("bool", "    case true .. false then\n    else\n"), "empty range true .. false");
}

#[test]
fn value_match_items_are_constants_of_the_subject_type() {
    let m = |params: &str, subject: &str, arms: &str| format!("type Small = i32\nconst A: Small = 1\nconst B: i32 = 1\nproc f({})\n    match {}\n{}    end\nend\n{}", params, subject, arms, K);
    ok(&m("s: Small", "s", "    case A then\n    case 2 .. 5 then\n    else\n"));
    ok(&m("c: u8", "c", "    case 'a' ..= 'z', '_' then\n    else\n"));
    fails(&m("s: Small", "s", "    case B then\n    else\n"), "test.tmxl:6: expected Small, found i32");
    fails(&m("n: u64, k: u64", "n", "    case k then\n    else\n"), "test.tmxl:6: expected a compile-time constant");
    fails(&m("c: u8", "c", "    case 300 then\n    else\n"), "literal 300 does not fit u8");
    fails(&m("n: u64", "n", "    case true then\n    else\n"), "expected u64, found bool");
    fails(&m("n: u64", "n", "    case Some(v) then\n    else\n"), "test.tmxl:6: a binding needs a union case");
    fails(&m("n: u64", "n", "    case Nope then\n    else\n"), "unknown name 'Nope'");
    fails(&m("k: secret u64", "k", "    case 1 then\n    else\n"), "test.tmxl:5: secret values cannot steer control flow");
    fails(&m("f: f64", "f", "    case 1 then\n    else\n"), "match needs a union, an integer, a bool or a pointer to a union, found f64");
    fails(&m("s: str", "s", "    case 1 then\n    else\n"), "match needs a union, an integer, a bool or a pointer to a union, found str");
    fails(&m("p: @u64", "p", "    case 1 then\n    else\n"), "match needs a union, an integer, a bool or a pointer to a union, found @u64");
    fails(&m("p: port@u64", "p^", "    case 1 then\n    else\n"), "port@ accesses must be u8, u16 or u32, found u64");
    ok(&m("p: port@u8, q: mmio@u32", "p^", "    case 1 then\n        match q^\n        case 0 then\n        else\n        end\n    else\n"));
}

#[test]
fn stepped_and_reverse_loops_run() {
    assert_eq!(run("var n: u64 = 0\n var s: u64 = 0\n for i in 0 as u8 ..= 255 do\n n += 1\n s += i as u64\n end\n return n * 100000 + s"), 256 * 100000 + 32640);
    assert_eq!(run("var s: u64 = 0\n for i in 0 ..= 5 reverse do\n s <- s * 10 + i\n end\n return s"), 543210);
    assert_eq!(run("var s: u64 = 0\n for i in 0 .. 5 reverse do\n s <- s * 10 + i + 1\n end\n return s"), 54321);
    assert_eq!(run("var s: u64 = 0\n for i in 0 .. 10 by 3 do\n s <- s * 10 + i\n end\n return s"), 369);
    assert_eq!(run("var s: u64 = 0\n for i in 0 ..= 10 by 5 do\n s <- s * 100 + i\n end\n return s"), 510);
    assert_eq!(run("var s: u64 = 0\n for i in 1 .. 10 by 4 reverse do\n s <- s * 10 + i\n end\n return s"), 951);
    assert_eq!(run("var s: u64 = 0\n for i in 0 ..= 10 by 4 reverse do\n s <- s * 100 + i\n end\n return s"), 100602);
    // Steps that miss the end stop before the counter would wrap.
    assert_eq!(run("var n: u64 = 0\n for i in 250 as u8 ..= 255 by 4 do\n n <- n * 1000 + i as u64\n end\n return n"), 250254);
    assert_eq!(run("var n: u64 = 0\n for i in 0xFFFFFFFFFFFFFFF0 ..= 0xFFFFFFFFFFFFFFFF by 8 do\n n += 1\n end\n return n"), 2);
    assert_eq!(run("var n: u64 = 0\n for i in 0 ..= 0xFFFFFFFFFFFFFFFF by 0x8000000000000000 do\n n <- n + 1 + (i >> 60)\n end\n return n"), 10);
    assert_eq!(run("var n: u64 = 0\n for i in 0 ..= 0xFFFFFFFFFFFFFFFF by 0x8000000000000000 reverse do\n n <- n * 100 + 1 + (i >> 60)\n end\n return n"), 1608);
    assert_eq!(run("var n: u64 = 0\n for i in 0 .. 3 reverse do\n n <- n * 10 + i\n end\n return n"), 210);
    assert_eq!(run("var n: u64 = 0\n for i in 0 .. 0 by 2 do\n n += 1\n end\n for j in 0 .. 0 reverse do\n n += 1\n end\n for k in 1 ..= 0 do\n n += 1\n end\n return n"), 0);
    // Signed ranges and the extremes of i64.
    assert_eq!(run("var n: i64 = 0\n var c: u64 = 0\n for i in -3 as i32 ..= 3 by 2 do\n n += i as i64\n c += 1\n end\n return c * 10 + (n == 0) as u64"), 41);
    assert_eq!(run("var c: u64 = 0\n for i in 5 as i32 ..= -1 do\n c += 1\n end\n for j in -3 as i32 .. -3 do\n c += 1\n end\n return c"), 0);
    assert_eq!(run("var c: u64 = 0\n var last: i64 = 0\n for i in 0x7FFFFFFFFFFFFFFD as i64 ..= 0x7FFFFFFFFFFFFFFF do\n c += 1\n last <- i\n end\n return c * 10 + (last == 0x7FFFFFFFFFFFFFFF) as u64"), 31);
    assert_eq!(run("var c: u64 = 0\n var last: i64 = 1\n for i in -0x8000000000000000 as i64 ..= -0x7FFFFFFFFFFFFFFE reverse do\n c += 1\n last <- i\n end\n return c * 10 + (last == -0x8000000000000000) as u64"), 31);
    assert_eq!(run("var c: u64 = 0\n for i in -0x8000000000000000 as i64 ..= 0x7FFFFFFFFFFFFFFF by 0x4000000000000000 do\n c += 1\n end\n return c"), 4);
    // continue goes to the step in every form, and break leaves.
    let src = "proc kmain(u: u64) -> u64 in boot
    var a: u64 = 0
    for i in 0 ..= 9 by 2 do
        if i == 4 then continue end
        a += i
    end
    var b: u64 = 0
    for i in 0 ..= 9 reverse do
        if i % 3 == 0 then continue end
        if i == 2 then break end
        b += i
    end
    var c: u64 = 0
    outer: for i in 0 .. 4 reverse do
        for j in 0 ..= 6 by 3 do
            if j == 3 then continue outer end
            c += 1
        end
    end
    var d: u64 = 0
    for i in 0 ..= 3 do
        if i == 1 then continue end
        d += 1
    end
    return a * 1000000 + b * 1000 + c * 10 + d
end
";
    assert_eq!(run_program(src), 16 * 1000000 + (8 + 7 + 5 + 4) * 1000 + 4 * 10 + 3);
}

#[test]
fn value_matches_run() {
    let src = "type Level = i32
const LOW: Level = -128
const HIGH: Level = 127
record H
    len: u16be
end
static h: H
static calls: u64
proc classify(c: u8) -> u64
    match c
    case 'a' ..= 'z' then return 1
    case 'A' ..= 'Z' then return 2
    case '0' ..= '9', '_' then return 3
    else return 0
    end
    return 9
end
proc big(x: u64) -> u64
    match x
    case 0x100000000 then return 1
    case 0xFFFFFFFFFFFFFFFF then return 2
    case 0x80000000 ..= 0xFFFFFFFF then return 3
    case 0x100000001 .. 0x200000000 then return 4
    case 0 .. 0x80000000 then return 5
    else return 6
    end
    return 9
end
proc sign(v: i64) -> u64
    match v
    case -0x8000000000000000 then return 1
    case -0x7FFFFFFFFFFFFFFF ..= -1 then return 2
    case 0 then return 3
    case 1 ..= 0x7FFFFFFFFFFFFFFE then return 4
    case 0x7FFFFFFFFFFFFFFF then return 5
    end
    return 9
end
proc level(l: Level) -> u64
    match l
    case LOW ..= -1 then return 1
    case 0 then return 2
    case 1 ..= HIGH then return 3
    case -5000 then return 4
    else return 5
    end
    return 9
end
proc flag(b: bool) -> u64
    match b
    case true then return 1
    case false then return 2
    end
    return 9
end
proc half(x: i32) -> u64
    match x
    case -0x7FFFFFFF - 1 ..= -1 then return 1
    case 0 ..= 0x7FFFFFFF then return 2
    end
    return 9
end
proc next() -> u64
    calls += 1
    return 7
end
proc kmain(u: u64) -> u64 in boot
    var r: u64 = classify('q') * 1000 + classify('Q') * 100 + classify('7') * 10 + classify('_')
    r <- r * 10 + classify('-')
    var s: u64 = 0
    s <- big(0x100000000) * 10000000 + big(0xFFFFFFFFFFFFFFFF) * 1000000 + big(0x80000000) * 100000 + big(0xFFFFFFFF) * 10000
    s <- s + big(0x100000001) * 1000 + big(0x1FFFFFFFF) * 100 + big(0x7FFFFFFF) * 10 + big(0x200000000)
    var t: u64 = sign(-0x8000000000000000) * 10000 + sign(-1) * 1000 + sign(0) * 100 + sign(0x7FFFFFFFFFFFFFFE) * 10 + sign(0x7FFFFFFFFFFFFFFF)
    var l: u64 = level(-128) * 10000 + level(0) * 1000 + level(127) * 100 + level(-5000) * 10 + level(128)
    var f: u64 = flag(true) * 10 + flag(false) + half(-1) * 1000 + half(0x7FFFFFFF) * 100
    h.len <- 0x1234
    var e: u64 = 0
    match h.len
    case 0x1234 then e <- 1
    case 0x3412 then e <- 2
    else e <- 3
    end
    match next()
    case 1 then e += 10
    case 2 ..= 6 then e += 20
    case 7 then e += 30
    else e += 40
    end
    return r * 0 + s * 0 + t * 0 + l * 0 + f * 0 + e + calls * 100
end
";
    assert_eq!(run_program(src), 131);
    let check = |call: &str, want: u64| {
        let s = src.replace("    return r * 0 + s * 0 + t * 0 + l * 0 + f * 0 + e + calls * 100", &format!("    return {}", call));
        assert_eq!(run_program(&s), want, "{}", call);
    };
    check("r", 12330);
    check("s", 12334456);
    check("t", 12345);
    check("l", 12345);
    check("f", 1212);
}

const SANDBOX: &str = "record R
    v: u64
end
proc pick(p: @R) -> u64
    match p.v
    case 1 then return 10
    case 2 ..= 9 then return 20
    else return 30
    end
    return 0
end
proc kmain(u: u64) -> u64 in boot
    var r: R
    r.v <- 5
    return pick(&r)
end
";

#[test]
fn a_value_match_checks_its_subject_once_in_a_run_program() {
    let out = generate_mode(SANDBOX, true);
    let start = out.symbols.iter().find(|(n, _)| n == "pick").map(|(_, v)| *v as usize).unwrap();
    let end = out.symbols.iter().find(|(n, _)| n == "kmain").map(|(_, v)| *v as usize).unwrap();
    // The checks start with `lea rcx, [rip + sys_low]`; one subject, one check.
    let low = out.symbols.iter().find(|(n, _)| n == "sys_low").map(|(_, v)| *v as i64).unwrap();
    let checks = (start..end - 7)
        .filter(|&at| out.blob[at..at + 3] == [0x48, 0x8D, 0x0D] && at as i64 + 7 + i32::from_le_bytes(out.blob[at + 3..at + 7].try_into().unwrap()) as i64 == low)
        .count();
    assert_eq!(checks, 1);
    assert_eq!(run_program(SANDBOX), 20);
    assert_eq!(crate::host::run(&out).unwrap_or_else(|e| panic!("{}", e)), 20);
}
