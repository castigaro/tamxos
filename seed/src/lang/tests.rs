//! Front-end tests: parsing, checking and code generation of small programs.

use super::ast::*;
use super::*;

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

const SKETCH: &str = r#"
-- Spaces say where bytes live, contexts say when code runs.
use "font.tmxl"

const COM1: u16 = 0x3F8
static com1 : port@u8 = 0x3F8
static ticks : u64 = 0
static buffer : [u8; 64]

record BootInfo
    magic : u64
    fb_addr : u64
    fb_pitch : u32   fb_width : u32
    align 8
    fb_height : u32
end

proc putc(c: u8) in any
    while com1[5] & 0x20 == 0 do cpu.pause() end
    com1[0] <- c
end

proc puts(s: str)
    for i in 0 .. s.len do putc(s.bytes[i]) end
end

proc put_pixel(fb: mmio@u32, pitch: u32, x: u32, y: u32, rgb: u32) in any
    fb[y * (pitch / 4) + x] <- rgb
end

proc kmain(info: @BootInfo) in boot
    fb = trust mmio@u32 info.fb_addr
    var n: u64 = 0
    if info.fb_addr != 0 and not (n == 1) then
        put_pixel(fb, info.fb_pitch, 10, 10, 0xFF8800)
    elif n > 2 then
        n <- n + 1
    else
        n <- ~n
    end
    puts("TamXOs 0.0.1 booted\n")
    p = &buffer[3]
    p^ <- 'A' as u8
    size = sizeof(BootInfo)
    loop cpu.hlt() end
end

asm proc outb(port: u16, value: u8)
    mov dx, [rbp + 24]
    mov al, [rbp + 16]
    out dx, al
    ret
end
"#;

#[test]
fn parses_the_sketch() {
    let p = parse_ok(SKETCH);
    assert_eq!(p.uses.len(), 1);
    assert_eq!(p.consts.len(), 1);
    assert_eq!(p.statics.len(), 3);
    assert_eq!(p.records.len(), 1);
    assert_eq!(p.records[0].fields.len(), 5);
    assert!(p.records[0].fields[4].align.is_some());
    assert_eq!(p.procs.len(), 5);
    assert_eq!(p.procs[0].ctx, Ctx::Any);
    assert_eq!(p.procs[3].name, "kmain");
    assert_eq!(p.procs[3].ctx, Ctx::Boot);
    match &p.procs[4].body {
        ProcBody::Asm(text) => assert!(text.contains("out dx, al")),
        _ => panic!("expected asm body"),
    }
    match &p.procs[3].body {
        ProcBody::Code(stmts) => {
            assert_eq!(stmts.len(), 8);
            assert!(matches!(stmts[0].kind, StmtKind::Bind { mutable: false, .. }));
            assert!(matches!(stmts[1].kind, StmtKind::Bind { mutable: true, .. }));
            match &stmts[2].kind {
                StmtKind::If { arms, otherwise } => {
                    assert_eq!(arms.len(), 2);
                    assert!(otherwise.is_some());
                }
                _ => panic!("expected if"),
            }
            assert!(matches!(stmts[7].kind, StmtKind::Loop { .. }));
        }
        _ => panic!("expected code body"),
    }
}

#[test]
fn precedence_is_go_like() {
    let p = parse_ok("proc f() -> bool\n    return a & m == 0 and b + c * d < e or x\nend\n");
    let stmts = match &p.procs[0].body {
        ProcBody::Code(s) => s,
        _ => unreachable!(),
    };
    let e = match &stmts[0].kind {
        StmtKind::Return(Some(e)) => e,
        _ => panic!(),
    };
    fn show(e: &Expr) -> String {
        match &e.kind {
            ExprKind::Name(n) => n.clone(),
            ExprKind::Int(v) => v.to_string(),
            ExprKind::Binary(op, l, r) => format!("({} {} {})", show(l), op.symbol(), show(r)),
            _ => "?".to_string(),
        }
    }
    assert_eq!(show(e), "((((a & m) == 0) and ((b + (c * d)) < e)) or x)");
}

#[test]
fn parse_errors_name_the_line() {
    let e = parse_err("proc f()\n    x = \nend\n");
    assert!(e.starts_with("test.tmxl:2:"), "{}", e);
    let e = parse_err("proc f()\n    if x then\nend\n");
    assert!(e.contains("end of file") || e.contains("expected"), "{}", e);
    let e = parse_err("static a: [u8 4]\n");
    assert!(e.contains("[T; N]"), "{}", e);
}

#[test]
fn newlines_inside_brackets_are_ignored() {
    let p = parse_ok("static t: [u8; 4] = [\n    1, 2,\n    3, 4\n]\n");
    match &p.statics[0].init {
        Some(Expr { kind: ExprKind::ArrayLit(items), .. }) => assert_eq!(items.len(), 4),
        _ => panic!(),
    }
}

#[test]
fn secret_types_parse() {
    let p = parse_ok("proc f(a: secret u64, b: secret@u8, c: @secret u8, d: [secret u8; 4])\nend\n");
    let params = &p.procs[0].params;
    assert!(matches!(&params[0].ty, TypeExpr::Secret(t) if matches!(t.as_ref(), TypeExpr::Name(n) if n == "u64")));
    for param in &params[1..3] {
        match &param.ty {
            TypeExpr::Ptr(Space::Mem, t) => assert!(matches!(t.as_ref(), TypeExpr::Secret(i) if matches!(i.as_ref(), TypeExpr::Name(n) if n == "u8"))),
            other => panic!("expected a mem pointer, found {:?}", other),
        }
    }
    assert!(matches!(&params[3].ty, TypeExpr::Array(t, _) if matches!(t.as_ref(), TypeExpr::Secret(_))));
    let e = parse_err("proc f(secret: u8)\nend\n");
    assert!(e.contains("expected a name, found 'secret'"), "{}", e);
}

const UNIONS: &str = "record Pair
    a : u64
    b : u64
end

union Shape
    Circle : u64
    Rect   : @Pair
    Empty
end

union Bit Zero One end

proc f(s: @Shape, t: @Shape) -> bool
    t^ <- Shape.Circle(5)
    t^ <- Shape.Empty
    match s
    case Circle(r) then
        return r == 1
    case Rect(p) then return p.a == 2
    case Empty then
    else
        return false
    end
    return s is Circle as u64 == 1 and not (t is Empty)
end
";

fn proc_body(p: &Program, i: usize) -> &[Stmt] {
    match &p.procs[i].body {
        ProcBody::Code(s) => s,
        _ => panic!("expected a code body"),
    }
}

#[test]
fn unions_parse() {
    let p = parse_ok(UNIONS);
    assert_eq!(p.unions.len(), 2);
    let shape = &p.unions[0];
    assert_eq!(shape.name, "Shape");
    let names: Vec<&str> = shape.cases.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["Circle", "Rect", "Empty"]);
    assert!(matches!(&shape.cases[0].1, Some(TypeExpr::Name(n)) if n == "u64"));
    assert!(matches!(&shape.cases[1].1, Some(TypeExpr::Ptr(Space::Mem, _))));
    assert!(shape.cases[2].1.is_none());
    assert_eq!(p.unions[1].cases.len(), 2);
    let stmts = proc_body(&p, 0);
    match &stmts[0].kind {
        StmtKind::Assign { value, .. } => match &value.kind {
            ExprKind::Call(callee, args) => {
                assert!(matches!(&callee.kind, ExprKind::Field(b, c) if c == "Circle" && matches!(&b.kind, ExprKind::Name(n) if n == "Shape")));
                assert_eq!(args.len(), 1);
            }
            other => panic!("expected a call, found {:?}", other),
        },
        _ => panic!("expected an assignment"),
    }
    assert!(matches!(&stmts[1].kind, StmtKind::Assign { value: Expr { kind: ExprKind::Field(_, c), .. }, .. } if c == "Empty"));
}

/// The case name of an item that is a plain name.
fn item_name(i: &CaseItem) -> &str {
    match (&i.lo.kind, &i.hi) {
        (ExprKind::Name(n), None) => n,
        other => panic!("expected a case name, found {:?}", other),
    }
}

#[test]
fn match_and_is_parse() {
    let p = parse_ok(UNIONS);
    let stmts = proc_body(&p, 0);
    match &stmts[2].kind {
        StmtKind::Match { subject, arms, otherwise } => {
            assert!(matches!(&subject.kind, ExprKind::Name(n) if n == "s"));
            assert!(arms.iter().all(|a| a.items.len() == 1));
            let cases: Vec<(&str, Option<&str>, usize)> = arms.iter().map(|a| (item_name(&a.items[0]), a.bind.as_deref(), a.body.len())).collect();
            assert_eq!(cases, [("Circle", Some("r"), 1), ("Rect", Some("p"), 1), ("Empty", None, 0)]);
            assert_eq!(arms[0].line, 18);
            assert!(arms[0].id != arms[1].id && arms[1].id != arms[2].id && arms[0].id != stmts[2].id);
            assert_eq!(otherwise.as_ref().map(|b| b.len()), Some(1));
        }
        _ => panic!("expected a match"),
    }
    let e = match &stmts[3].kind {
        StmtKind::Return(Some(e)) => e,
        _ => panic!("expected a return"),
    };
    fn show(e: &Expr) -> String {
        match &e.kind {
            ExprKind::Name(n) => n.clone(),
            ExprKind::Int(v) => v.to_string(),
            ExprKind::Is(x, c) => format!("({} is {})", show(x), c),
            ExprKind::Cast(x, _) => format!("({} as T)", show(x)),
            ExprKind::Unary(UnOp::Not, x) => format!("(not {})", show(x)),
            ExprKind::Binary(op, l, r) => format!("({} {} {})", show(l), op.symbol(), show(r)),
            _ => "?".to_string(),
        }
    }
    assert_eq!(show(e), "((((s is Circle) as T) == 1) and (not (t is Empty)))");
}

#[test]
fn union_keywords_are_reserved() {
    for kw in ["union", "match", "case", "is"] {
        let e = parse_err(&format!("proc f({}: u8)\nend\n", kw));
        assert!(e.contains(&format!("expected a name, found '{}'", kw)), "{}", e);
    }
    let e = parse_err("proc f(s: @u8)\n    match s\n    end\nend\n");
    assert!(e.contains("expected 'case', found 'end'"), "{}", e);
    let e = parse_err("proc f(s: @u8)\n    match s\n    case A(x y) then\n    end\nend\n");
    assert!(e.contains("expected ')'"), "{}", e);
    let e = parse_err("proc f(s: @u8)\n    match s\n    case A\n    end\nend\n");
    assert!(e.contains("expected 'then'"), "{}", e);
    let e = parse_err("proc f(s: @u8) -> bool\n    return s is 3\nend\n");
    assert!(e.contains("expected a name, found number 3"), "{}", e);
    let e = parse_err("proc f()\n    case A then\nend\n");
    assert!(e.contains("expected 'end', found 'case'"), "{}", e);
}

#[test]
fn named_types_parse() {
    let p = parse_ok("type BlobIndex = u64\ntype Small = u8 -- one byte\nproc f(b: BlobIndex) -> Small\nend\n");
    let names: Vec<(&str, u32)> = p.types.iter().map(|t| (t.name.as_str(), t.line)).collect();
    assert_eq!(names, [("BlobIndex", 1), ("Small", 2)]);
    assert!(matches!(&p.types[0].base, TypeExpr::Name(n) if n == "u64"));
    assert!(matches!(&p.procs[0].params[0].ty, TypeExpr::Name(n) if n == "BlobIndex"));
    let p = parse_ok("type S = secret u8\ntype P = @u8\n");
    assert!(matches!(&p.types[0].base, TypeExpr::Secret(_)));
    assert!(matches!(&p.types[1].base, TypeExpr::Ptr(Space::Mem, _)));
    let mut merged = parse_ok("type A = u64\n");
    merged.merge(parse_ok("type B = u8\n"));
    assert_eq!(merged.types.len(), 2);
    let e = parse_err("type B u64\n");
    assert!(e.contains("test.tmxl:1: expected '=', found 'u64'"), "{}", e);
    let e = parse_err("type = u64\n");
    assert!(e.contains("expected a name, found '='"), "{}", e);
    let e = parse_err("type B = u64 u8\n");
    assert!(e.contains("unexpected 'u8' after statement"), "{}", e);
    let e = parse_err("proc f()\n    type B = u64\nend\n");
    assert!(e.contains("test.tmxl:2: expected an expression, found 'type'"), "{}", e);
    let e = parse_err("proc f(type: u8)\nend\n");
    assert!(e.contains("expected a name, found 'type'"), "{}", e);
}

const MATCH_FORMS: &str = "union Shape
    Circle : u64
    Rect   : u64
    Empty
end

proc f(s: @Shape) -> u64
    match s
    case Circle, Rect then
        return 1
    case Empty then
    end
    if s is Circle(r) then
        return r
    elif s is Rect(w) then
        return w
    elif s is Empty then
    end
    return 0
end
";

#[test]
fn multi_case_arms_and_is_bindings_parse() {
    let p = parse_ok(MATCH_FORMS);
    let stmts = proc_body(&p, 0);
    match &stmts[0].kind {
        StmtKind::Match { arms, otherwise, .. } => {
            let cases: Vec<(Vec<&str>, Option<&str>, u32)> =
                arms.iter().map(|a| (a.items.iter().map(item_name).collect(), a.bind.as_deref(), a.line)).collect();
            assert_eq!(cases, [(vec!["Circle", "Rect"], None, 9), (vec!["Empty"], None, 11)]);
            assert!(otherwise.is_none());
        }
        _ => panic!("expected a match"),
    }
    match &stmts[1].kind {
        StmtKind::If { arms, otherwise } => {
            let conds: Vec<(String, u32)> = arms
                .iter()
                .map(|(c, _)| match &c.kind {
                    ExprKind::IsBind(x, case, bound) if matches!(&x.kind, ExprKind::Name(n) if n == "s") => {
                        (format!("{}({})", case, bound), c.line)
                    }
                    ExprKind::Is(_, case) => (case.clone(), c.line),
                    other => panic!("expected is, found {:?}", other),
                })
                .collect();
            assert_eq!(conds, [("Circle(r)".to_string(), 13), ("Rect(w)".to_string(), 15), ("Empty".to_string(), 17)]);
            assert!(otherwise.is_none());
        }
        _ => panic!("expected an if"),
    }
    let arm = |text: &str| parse_err(&format!("proc f(s: @u8)\n    match s\n    {}\n    end\nend\n", text));
    let e = arm("case A, B(x) then");
    assert!(e.contains("test.tmxl:3: a binding needs a single case"), "{}", e);
    let e = arm("case A, then");
    assert!(e.contains("expected an expression, found 'then'"), "{}", e);
    let e = arm("case A(x), B then");
    assert!(e.contains("test.tmxl:3: a binding needs a single case"), "{}", e);
    let e = arm("case A B then");
    assert!(e.contains("expected 'then', found 'B'"), "{}", e);
    let cond = |text: &str| parse_err(&format!("proc f(s: @u8)\n    if {} then\n    end\nend\n", text));
    let e = cond("s is A()");
    assert!(e.contains("test.tmxl:2: expected a name, found ')'"), "{}", e);
    let e = cond("s is A(x y)");
    assert!(e.contains("expected ')', found 'y'"), "{}", e);
    let e = cond("s is A(3)");
    assert!(e.contains("expected a name, found number 3"), "{}", e);
}

/// Two asm procs before kmain; `tail` is the rest of kmain's body, starting on line 10.
fn after_two_asm_procs(tail: &str) -> String {
    format!(
        "asm proc seven() -> u64\n    mov rax, 7\n    ret\nend\nasm proc eight() -> u64\n    mov rax, 8\n    ret\nend\nproc kmain(u: u64) -> u64 in boot\n{}\nend\n",
        tail
    )
}

fn check_err(src: &str) -> String {
    let prog = parse_ok(src);
    match sema::check(&prog, std::path::Path::new(".")) {
        Ok(_) => panic!("expected a check error for {:?}", src),
        Err(e) => e,
    }
}

fn generate_err(src: &str) -> String {
    let prog = parse_ok(src);
    let c = sema::check(&prog, std::path::Path::new(".")).unwrap_or_else(|e| panic!("{}", e));
    match codegen::generate(&c, 0, 0, codegen::EntryKind::Host, false) {
        Ok(_) => panic!("expected a code generation error for {:?}", src),
        Err(e) => e,
    }
}

#[test]
fn line_numbers_after_asm_bodies_are_exact() {
    let toks = lexer::lex("asm proc f()\n    nop\nend\nx\n").unwrap();
    let lines: Vec<u32> = toks.iter().map(|t| t.line).collect();
    assert_eq!(lines, [1, 1, 1, 1, 1, 1, 2, 3, 3, 4, 4, 5, 5]);
    assert!(matches!(&toks[9].tok, lexer::Tok::Ident(n) if n == "x"));
    let toks = lexer::lex("asm proc f()\n    nop\nend").unwrap();
    assert_eq!(toks.last().map(|t| t.line), Some(3));
    let one = "-- The error is on line 9, after one asm proc body.\nasm proc seven() -> u64\n    mov rax, 7\n    ret\nend\n\nproc kmain(u: u64) -> u64 in boot\n    var x: u64 = seven()\n    return x + answer\nend\n";
    let e = check_err(one);
    assert!(e.starts_with("test.tmxl:9: unknown name 'answer'"), "{}", e);
    let e = check_err(&after_two_asm_procs("    return seven() + eight() + answer"));
    assert!(e.starts_with("test.tmxl:10: unknown name 'answer'"), "{}", e);
    let e = parse_err(&after_two_asm_procs("    x = "));
    assert!(e.starts_with("test.tmxl:10: expected an expression"), "{}", e);
    let e = parse_err(&after_two_asm_procs("    x = 0q1"));
    assert!(e.starts_with("test.tmxl:line 10: bad number 0q1"), "{}", e);
    let e = parse_err("asm proc f()\n    nop\nend\nasm proc g()\n    nop\nend\nproc h()\n    if x then\n");
    assert!(e.starts_with("test.tmxl:9: unexpected end of file inside a block"), "{}", e);
}

#[test]
fn errors_inside_an_asm_body_name_its_header_line() {
    let src = after_two_asm_procs("    return seven() + eight() + broken()")
        + "asm proc broken() -> u64\n    mov rax, 9\n    frob rax\n    ret\nend\n";
    let e = generate_err(&src);
    assert!(e.starts_with("test.tmxl:12 (asm proc broken):2: unknown instruction 'frob'"), "{}", e);
    let e = generate_err(&after_two_asm_procs("    return seven() + eight()").replace("mov rax, 8", "mov rax, 0q8"));
    assert!(e.starts_with("test.tmxl:5 (asm proc eight): line 1: bad number 0q8"), "{}", e);
}
