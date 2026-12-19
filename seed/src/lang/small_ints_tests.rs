//! The signed integers `i8` and `i16` (M107): type names, literals, the checker's rules, the code of loads and conversions, and programs run on the host.

use super::codegen::{EntryKind, generate};
use super::host_tests::{generate_mode, run_program};
use super::parse_source;
use super::sema::check;
use super::sema_tests::{fails, ok};
use crate::host;
use std::path::Path;

const K: &str = "proc kmain(u: u64) in boot\nend\n";

fn run(body: &str) -> u64 {
    run_program(&format!("proc kmain(unused: u64) -> u64 in boot\n{}\nend\n", body))
}

fn try_run(src: &str) -> Result<u64, String> {
    let mut id = 0;
    let prog = parse_source(src, "test.tmxl", &mut id).unwrap_or_else(|e| panic!("{}", e));
    let c = check(&prog, Path::new(".")).unwrap_or_else(|e| panic!("{}", e));
    let out = generate(&c, 0, 0, EntryKind::Host, false).unwrap_or_else(|e| panic!("{}", e));
    host::run(&out)
}

fn has(blob: &[u8], seq: &[u8]) -> bool {
    blob.windows(seq.len()).any(|w| w == seq)
}

#[test]
fn the_small_types_are_type_names() {
    ok(&format!("type Delta = i16\ntype Tiny = i8\nrecord R\n    a: i8\n    b: i16\nend\nunion U\n    A : i8\n    B : i16\nend\nstatic s: [i16; 4]\nproc f(p: @i8, q: mmio@i16, r: @R, d: Delta, t: secret i8) -> i16\n    return s[0] + q^ + r.b + p^ as i16 + d as i16\nend\n{}", K));
    // The names stay free as names of values.
    ok(&format!("proc f(i8: u64, i16: u64) -> u64\n    return i8 + i16\nend\n{}", K));
    for name in ["i8", "i16"] {
        fails(&format!("record {}\n    a: u8\nend\n", name), &format!("test.tmxl:1: type '{}' is already defined", name));
        fails(&format!("union {}\n    A\nend\n", name), &format!("type '{}' is already defined", name));
        fails(&format!("type {} = u64\n", name), &format!("type '{}' is already defined", name));
    }
    fails(&format!("proc f(a: i8, b: i16) -> i16\n    return a + b\nend\n{}", K), "+ needs two integers of the same type, found i8 and i16");
    fails(&format!("proc f(a: i8) -> u8\n    return a\nend\n{}", K), "expected u8, found i8");
    fails(&format!("proc f(p: port@i8) -> i8\n    return p^\nend\n{}", K), "port@ accesses must be u8, u16 or u32, found i8");
    fails(&format!("proc f(p: port@i16, v: i16)\n    p^ <- v\nend\n{}", K), "port@ accesses must be u8, u16 or u32, found i16");
    fails(&format!("proc f(s: secret i16) -> u64\n    if s < 0 then return 1 end\n    return 0\nend\n{}", K), "secret values cannot steer control flow");
    fails(&format!("proc f(s: secret i8) -> i8\n    return 10 / s\nend\n{}", K), "test.tmxl:2: division by or of a secret value is not constant-time");
}

#[test]
fn literals_fit_the_signed_ranges() {
    ok(&format!("const A: i8 = 127\nconst B: i8 = -127\nconst C: i16 = 32767\nconst D: i16 = -32767\nconst E: i8 = 0xFFFFFFFFFFFFFF80\n{}", K));
    fails(&format!("const A: i8 = 128\n{}", K), "literal 128 does not fit i8");
    fails(&format!("const A: i16 = 32768\n{}", K), "literal 32768 does not fit i16");
    fails(&format!("const A: i16 = 0xFFFFFFFFFFFF7FFF\n{}", K), "literal 18446744073709518847 does not fit i16");
    // As for i32, the literal is checked before its minus: the smallest value is written -127 - 1.
    fails(&format!("const A: i8 = -128\n{}", K), "literal 128 does not fit i8");
    fails(&format!("proc f(x: i8) -> i8\n    return x + 200\nend\n{}", K), "literal 200 does not fit i8");
}

#[test]
fn a_small_signed_index_is_checked() {
    let c = ok(&format!("static a: [u64; 256]\nproc f(b: u8, c: i8, d: i16) -> u64\n    return a[b] + a[c] + a[d]\nend\n{}", K));
    assert_eq!((c.index_proven, c.index_checks.len()), (1, 2));
    let neg = "static a: [u8; 4]\nproc kmain(u: u64) -> u64 in boot\n    var i: i8 = -2\n    return a[i] as u64\nend\n";
    assert_eq!(try_run(neg), Err(format!("fault: index {} out of range 4 at test.tmxl:4", -2i64)));
    let neg16 = "static a: [u8; 4]\nproc kmain(u: u64) -> u64 in boot\n    var i: i16 = -300\n    return a[i] as u64\nend\n";
    assert_eq!(try_run(neg16), Err(format!("fault: index {} out of range 4 at test.tmxl:4", -300i64)));
}

#[test]
fn loads_sign_extend_and_values_normalize() {
    let src = "static b: i8\nstatic w: i16\nproc f(p: @i8, q: @i16, x: i64) -> i64\n    v = x as i8\n    u = x as i16\n    return p^ as i64 + q^ as i64 + v as i64 + u as i64 + b as i64 + w as i64\nend\nproc kmain(u: u64) -> u64 in boot\n    return 0\nend\n";
    let out = generate_mode(src, false);
    // movsx rax, byte [rax]; movsx rax, word [rax]; movsx rax, al; movsx rax, ax.
    assert!(has(&out.blob, &[0x48, 0x0F, 0xBE, 0x00]), "movsx rax, byte [rax]");
    assert!(has(&out.blob, &[0x48, 0x0F, 0xBF, 0x00]), "movsx rax, word [rax]");
    assert!(has(&out.blob, &[0x48, 0x0F, 0xBE, 0xC0]), "movsx rax, al");
    assert!(has(&out.blob, &[0x48, 0x0F, 0xBF, 0xC0]), "movsx rax, ax");
    // A local reads its slot through rbp.
    let local = "proc f(x: i64) -> i64\n    var a: i8 = x as i8\n    var b: i16 = x as i16\n    return a as i64 + b as i64\nend\nproc kmain(u: u64) -> u64 in boot\n    return 0\nend\n";
    let out = generate_mode(local, false);
    assert!(has(&out.blob, &[0x48, 0x0F, 0xBE, 0x45, 0xF8]), "movsx rax, byte [rbp-8]");
    assert!(has(&out.blob, &[0x48, 0x0F, 0xBF, 0x45, 0xF0]), "movsx rax, word [rbp-0x10]");
    // Stores move one and two bytes, as for u8 and u16.
    let store = "proc f(p: @i8, q: @i16)\n    p^ <- -1\n    q^ <- -1\nend\nproc kmain(u: u64) -> u64 in boot\n    return 0\nend\n";
    let out = generate_mode(store, false);
    assert!(has(&out.blob, &[0x88, 0x01]), "mov [rcx], al");
    assert!(has(&out.blob, &[0x66, 0x89, 0x01]), "mov [rcx], ax");
}

#[test]
fn arithmetic_wraps_and_is_signed() {
    assert_eq!(run("var x: i8 = 127\n x += 1\n return (x == -127 - 1) as u64"), 1);
    assert_eq!(run("var x: i16 = 32767\n x += 1\n return (x == -32767 - 1) as u64"), 1);
    assert_eq!(run("var x: i8 = -127 - 1\n x -= 1\n return (x == 127) as u64"), 1);
    assert_eq!(run("var x: i8 = 100\n y = x * 3\n return y as u8 as u64"), 44);
    assert_eq!(run("var a: i8 = -7\n var b: i8 = 2\n return ((a / b == -3) and (a % b == -1) and (7 / (0 - b) == -3) and (7 % (0 - b) == 1)) as u64"), 1);
    assert_eq!(run("var a: i16 = -30001\n var b: i16 = 1000\n return ((a / b == -30) and (a % b == -1)) as u64"), 1);
    assert_eq!(run("var a: i8 = -127 - 1\n var m: i8 = -1\n return (a / m == -127 - 1 and a % m == 0) as u64"), 1);
    assert_eq!(run("var a: i8 = -8\n var b: i16 = -1\n return ((a >> 1 == -4) and (a >> 7 == -1) and (b >> 15 == -1) and (a << 4 == -127 - 1)) as u64"), 1);
    assert_eq!(run("var a: i8 = -1\n var b: i8 = 1\n var c: i16 = -300\n var d: i16 = 300\n return ((a < b) and (c < d) and (a <= b) and (d > c) and (d >= c) and not (a > b)) as u64"), 1);
    assert_eq!(run("var a: i8 = 5\n return (-a == -5 and ~a == -6) as u64"), 1);
    // Constants fold to the same values.
    assert_eq!(run("return ((127 as i8 + 1 == -127 - 1) and (-7 as i8 / 2 == -3) and (-7 as i16 % 2 == -1) and (-8 as i8 >> 1 == -4) and (100 as i8 * 3 == 44)) as u64"), 1);
}

#[test]
fn conversions_go_every_way() {
    let src = "static vi8: i8 = -100
static vi16: i16 = -30000
proc kmain(u: u64) -> u64 in boot
    var n: i8 = -2
    var m: i16 = -2
    var r: u64 = 0
    if n as u8 != 254 or n as u16 != 65534 or n as u32 != 0xFFFFFFFE or n as u64 != 0xFFFFFFFFFFFFFFFE then return 1 end
    if n as i16 != -2 or n as i32 != -2 or n as i64 != -2 or m as i8 != -2 or m as u8 != 254 then return 2 end
    var big: u64 = 0x1FF80
    var w: i32 = -200
    if big as i8 != -127 - 1 or big as i16 != -127 - 1 or w as i8 != 56 or w as i16 != -200 then return 3 end
    var s: u8 = 200
    var t: u16 = 40000
    if s as i8 != -56 or t as i16 != -25536 or t as i8 != 64 or s as i16 != 200 then return 4 end
    if true as i8 != 1 or false as i16 != 0 then return 5 end
    if n as f64 != -2.0 or m as f32 != -2.0 or vi16 as f64 != -30000.0 then return 6 end
    var f: f64 = -3.9
    var g: f64 = 1.0e10
    var h: f64 = -1.0e10
    var nan: f64 = 0.0
    nan <- nan / nan
    if f as i8 != -3 or g as i8 != 127 or h as i8 != -127 - 1 or nan as i8 != 0 then return 7 end
    if f as i16 != -3 or g as i16 != 32767 or h as i16 != -32767 - 1 or nan as i16 != 0 then return 8 end
    var e: f32 = 200.5
    var k: f32 = -40000.0
    if e as i8 != 127 or k as i16 != -32767 - 1 or e as i16 != 200 or k as i8 != -127 - 1 then return 9 end
    var x: f64 = 127.9
    var y: f64 = -128.9
    if x as i8 != 127 or y as i8 != -127 - 1 then return 10 end
    if vi8 as i64 != -100 or vi16 as i64 != -30000 then return 11 end
    -- The same conversions of constants fold to the same values.
    if -3.9 as i8 != -3 or 1.0e10 as i8 != 127 or -1.0e10 as i16 != -32767 - 1 or 200.5 as f32 as i8 != 127 then return 12 end
    if 0x1FF80 as i8 != -127 - 1 or 200 as u8 as i8 != -56 or -2 as i8 as u16 != 65534 or -30000 as i16 as f64 != -30000.0 then return 13 end
    r <- 0
    return r
end
";
    assert_eq!(run_program(src), 0);
}

#[test]
fn places_hold_small_values() {
    let src = "type Delta = i16
const STEP: Delta = -3
record R
    a: i8
    b: i16
    c: i8
end
union U
    A : i8
    B : i16
    C
end
static vals: [i16; 6]
static neg: i8 = -100
static rr: R
proc sum(p: @i16, n: u64) -> i16
    var s: i16 = 0
    for i in 0 .. n do
        s += p[i]
    end
    return s
end
proc kmain(u: u64) -> u64 in boot
    vals[0] <- -1
    vals[1] <- -2
    vals[2] <- 30000
    vals[3] <- 2767
    vals[4] <- 3000
    vals[5] <- -3000
    if sum(&vals[0], 4) != 32764 or sum(&vals[0], 5) != -32767 - 1 + 2996 then return 1 end
    rr.a <- -5
    rr.b <- -30000
    rr.c <- 100
    if rr.a as i64 + rr.b as i64 + rr.c as i64 != -29905 then return 2 end
    p = &rr.b
    p^ -= 2769
    if rr.b != 32767 then return 3 end
    var u: U
    u <- U.A(-7)
    var r: i64 = 0
    match u
    case A(x) then r <- x as i64
    case B(y) then r <- y as i64 * 100
    case C then r <- 1
    end
    u <- U.B(-300)
    if u is B(z) then r <- r + z as i64 end
    if r != -307 then return 4 end
    var d: Delta = 10
    d += STEP
    d <- d * STEP
    if d as i64 != -21 then return 5 end
    if neg as i64 != -100 then return 6 end
    var c: u64 = 0
    var t: i64 = 0
    for i in -127 as i8 - 1 ..= 127 do
        c += 1
        t += i as i64
    end
    if c != 256 or t != -128 then return 7 end
    c <- 0
    for i in -3 as i16 .. 3 do
        c += 1
    end
    for j in 100 as i8 ..= -100 do
        c += 100
    end
    for k in -127 as i8 - 1 ..= 127 by 64 reverse do
        c += 1000
    end
    if c != 6 + 4000 then return 8 end
    var m: u64 = 0
    for i in -127 as i8 - 1 ..= 127 do
        match i
        case -127 - 1 ..= -1 then m += 1
        case 0 then m += 1000
        case 1 ..= 127 then m += 1000000
        end
    end
    if m != 128 + 1000 + 127000000 then return 9 end
    var s: secret i16 = 300
    s <- s * 200
    var plain: i16 = s
    if plain as i64 != -5536 then return 10 end
    if sizeof(i8) != 1 or sizeof(i16) != 2 or sizeof(R) != 4 or sizeof(U) != 16 or sizeof([i16; 6]) != 12 then return 11 end
    return 0
end
";
    assert_eq!(run_program(src), 0);
    assert_eq!(host::run(&generate_mode(src, true)).unwrap_or_else(|e| panic!("{}", e)), 0);
}

#[test]
fn a_match_on_a_small_type_covers_its_values() {
    let m = |ty: &str, arms: &str| format!("proc f(x: {})\n    match x\n{}    end\nend\n{}", ty, arms, K);
    ok(&m("i8", "    case -127 - 1 ..= -1 then\n    case 0 ..= 127 then\n"));
    ok(&m("i16", "    case -32767 - 1 ..= 32767 then\n"));
    fails(&m("i8", "    case -127 ..= 127 then\n"), "match does not cover -128");
    fails(&m("i16", "    case -32767 - 1 ..= 32766 then\n"), "match does not cover 32767");
    fails(&m("i8", "    case -5 ..= 5 then\n    case 5 then\n    else\n"), "value 5 is matched twice");
    fails(&m("i8", "    case 200 then\n    else\n"), "literal 200 does not fit i8");
}
