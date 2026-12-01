//! Floating point in programs (ADR 0111): literals, arithmetic, conversions, folding and the float intrinsics.

use std::path::Path;

use super::host_tests::run_program;
use super::parse_source;
use super::sema::{check, check_kernel};
use super::sema_tests::{fails, ok};

fn run(body: &str) -> u64 {
    run_program(&format!("proc kmain(unused: u64) -> u64 in boot\n{}\nend\n", body))
}

/// Runs `expr` of type f64 with `a` and `b` as locals, so nothing folds, and returns its bits.
fn f64_op(a: f64, b: f64, expr: &str) -> u64 {
    run(&format!(
        "var a: f64 = float.from_bits(0x{:X})\n var b: f64 = float.from_bits(0x{:X})\n var r: f64 = {}\n return float.bits(r)",
        a.to_bits(),
        b.to_bits(),
        expr
    ))
}

fn f32_op(a: f32, b: f32, expr: &str) -> u32 {
    run(&format!(
        "var a: f32 = float.from_bits32(0x{:X})\n var b: f32 = float.from_bits32(0x{:X})\n var r: f32 = {}\n return float.bits(r) as u64",
        a.to_bits(),
        b.to_bits(),
        expr
    )) as u32
}

const VALUES: [f64; 12] = [0.0, -0.0, 1.0, -2.5, 0.1, 3.0e300, -7.0e-310, f64::INFINITY, f64::NEG_INFINITY, f64::NAN, 1.0e-30, 123456.789];

#[test]
fn f64_arithmetic_matches_the_processor() {
    for &a in &VALUES {
        for &b in &[0.1, -3.0, 0.0, f64::INFINITY, 1.0e308] {
            assert_eq!(f64_op(a, b, "a + b"), (a + b).to_bits(), "{} + {}", a, b);
            assert_eq!(f64_op(a, b, "a - b"), (a - b).to_bits(), "{} - {}", a, b);
            assert_eq!(f64_op(a, b, "a * b"), (a * b).to_bits(), "{} * {}", a, b);
            assert_eq!(f64_op(a, b, "a / b"), (a / b).to_bits(), "{} / {}", a, b);
        }
        assert_eq!(f64_op(a, 0.0, "-a"), (-a).to_bits(), "-{}", a);
        assert_eq!(f64_op(a, 0.0, "float.sqrt(a)"), a.sqrt().to_bits(), "sqrt {}", a);
    }
}

#[test]
fn f32_arithmetic_rounds_in_single_precision() {
    let vals = [0.0f32, -0.0, 1.0, 0.1, -2.5, 3.0e38, 1.0e-40, f32::INFINITY, f32::NAN, 16777217.0];
    for &a in &vals {
        for &b in &[0.3f32, -7.0, 0.0, 1.0e-3] {
            assert_eq!(f32_op(a, b, "a + b"), (a + b).to_bits(), "{} + {}", a, b);
            assert_eq!(f32_op(a, b, "a - b"), (a - b).to_bits(), "{} - {}", a, b);
            assert_eq!(f32_op(a, b, "a * b"), (a * b).to_bits(), "{} * {}", a, b);
            assert_eq!(f32_op(a, b, "a / b"), (a / b).to_bits(), "{} / {}", a, b);
        }
        assert_eq!(f32_op(a, 0.0, "-a"), (-a).to_bits(), "-{}", a);
        assert_eq!(f32_op(a, 0.0, "float.sqrt(a)"), a.sqrt().to_bits(), "sqrt {}", a);
    }
    // An f32 sum of three values rounds after each step, never once at the end.
    assert_eq!(f32_op(16777216.0, 1.0, "a + b + b"), (16777216.0f32 + 1.0 + 1.0).to_bits());
}

#[test]
fn comparisons_follow_ieee() {
    let cmp = |a: f64, b: f64| {
        run(&format!(
            "var a: f64 = float.from_bits(0x{:X})\n var b: f64 = float.from_bits(0x{:X})\n var m: u64 = 0\n if a < b then m <- m | 1 end\n if a <= b then m <- m | 2 end\n if a > b then m <- m | 4 end\n if a >= b then m <- m | 8 end\n if a == b then m <- m | 16 end\n if a != b then m <- m | 32 end\n return m",
            a.to_bits(),
            b.to_bits()
        ))
    };
    let want = |a: f64, b: f64| {
        (a < b) as u64 | ((a <= b) as u64) << 1 | ((a > b) as u64) << 2 | ((a >= b) as u64) << 3 | ((a == b) as u64) << 4 | ((a != b) as u64) << 5
    };
    for &a in &VALUES {
        for &b in &VALUES {
            assert_eq!(cmp(a, b), want(a, b), "{} vs {}", a, b);
        }
    }
    let m = run("var a: f32 = 0.5\n var n: f32 = float.from_bits32(0x7FC00000)\n var m: u64 = 0\n if a < 1.0 then m <- m | 1 end\n if n == n then m <- m | 2 end\n if n != n then m <- m | 4 end\n if not (n < a) and not (n >= a) then m <- m | 8 end\n return m");
    assert_eq!(m, 1 | 4 | 8);
}

#[test]
fn conversions_round_and_saturate() {
    for &x in &[0.0f64, -0.0, 0.99, -0.99, 1.5, -1.5, 255.9, 256.0, -1.0, 65535.5, 4294967295.7, 4294967296.0, -2147483648.9, 2147483647.9, 9.3e18, 1.8446744073709552e19, 2.0e19, -9.3e18, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let b = x.to_bits();
        let v = |t: &str| run(&format!("var x: f64 = float.from_bits(0x{:X})\n return x as {} as u64", b, t));
        assert_eq!(v("u8"), x as u8 as u64, "{} as u8", x);
        assert_eq!(v("u16"), x as u16 as u64, "{} as u16", x);
        assert_eq!(v("u32"), x as u32 as u64, "{} as u32", x);
        assert_eq!(v("u64"), x as u64, "{} as u64", x);
        assert_eq!(v("i64"), x as i64 as u64, "{} as i64", x);
        assert_eq!(run(&format!("var x: f64 = float.from_bits(0x{:X})\n return (x as i32) as i64 as u64", b)), x as i32 as i64 as u64, "{} as i32", x);
        assert_eq!(run(&format!("var x: f64 = float.from_bits(0x{:X})\n return float.bits(x as f32) as u64", b)), (x as f32).to_bits() as u64, "{} as f32", x);
        let f = x as f32;
        assert_eq!(run(&format!("var x: f32 = float.from_bits32(0x{:X})\n return x as i64 as u64", f.to_bits())), f as i64 as u64, "{} f32 as i64", f);
    }
    for &n in &[0u64, 1, 12345, (1 << 53) + 1, (1 << 63) - 1, 1 << 63, (1 << 63) + 1025, u64::MAX, 0x8000_0000_0000_0401, 0xFFFF_FFFF_FFFF_F800] {
        let r = run(&format!("var n: u64 = 0x{:X}\n return float.bits(n as f64)", n));
        assert_eq!(r, (n as f64).to_bits(), "{} as f64", n);
        let r = run(&format!("var n: u64 = 0x{:X}\n return float.bits(n as f32) as u64", n));
        assert_eq!(r, (n as f32).to_bits() as u64, "{} as f32", n);
        let r = run(&format!("var n: i64 = trust i64 0x{:X}\n return float.bits(n as f64)", n));
        assert_eq!(r, (n as i64 as f64).to_bits(), "{} as i64 as f64", n as i64);
    }
    assert_eq!(run("var a: f32 = 0.1\n return float.bits(a as f64)"), (0.1f32 as f64).to_bits());
    assert_eq!(run("var a: u8 = 200\n return float.bits(a as f64)"), 200.0f64.to_bits());
    assert_eq!(run("var a: i32 = -7\n return float.bits(a as f32) as u64"), (-7.0f32).to_bits() as u64);
}

#[test]
fn constants_fold_like_the_runtime() {
    let src = "const PI: f64 = 3.141592653589793\nconst TAU: f64 = 2.0 * PI\nconst THIRD: f32 = 1.0 / 3.0\nconst BIG: f64 = 1.0e308 * 10.0\nconst N: i64 = -2.75 as i64\nconst S: f64 = float.sqrt(2.0)\nproc kmain(u: u64) -> u64 in boot\n var two: f64 = 2.0\n var pi: f64 = PI\n var one: f32 = 1.0\n var three: f32 = 3.0\n var m: u64 = 0\n if TAU == two * pi then m <- m | 1 end\n if THIRD == one / three then m <- m | 2 end\n if BIG > 1.0e308 then m <- m | 4 end\n if N == -2 then m <- m | 8 end\n if S == float.sqrt(two) then m <- m | 16 end\n if -0.0 == 0.0 then m <- m | 32 end\n if float.bits(-0.0) == 0x8000000000000000 then m <- m | 64 end\n return m\nend\n";
    assert_eq!(run_program(src), 127);
    let c = ok("const TAU: f64 = 2.0 * 3.141592653589793\nconst H: f32 = 0x1.8p-1\nproc kmain(info: u64) in boot\nend\n");
    assert!(c.consts.values().any(|v| *v == (2.0f64 * std::f64::consts::PI).to_bits()));
    assert!(c.consts.values().any(|v| *v == 0.75f32.to_bits() as u64));
}

#[test]
fn literals_take_the_expected_type() {
    assert_eq!(run("var x: f64 = 1.5\n var y = x * 2 + 0.25\n return float.bits(y)"), 3.25f64.to_bits());
    assert_eq!(run("var x: f32 = 0.1\n return float.bits(x) as u64"), 0.1f32.to_bits() as u64);
    assert_eq!(run("var x = 0x1.8p3\n return float.bits(x)"), 12.0f64.to_bits());
    assert_eq!(run("var x = 1e3\n var y = 2.5E-1\n return float.bits(x + y)"), 1000.25f64.to_bits());
    assert_eq!(run("var x: f32 = 16777217\n return float.bits(x) as u64"), 16777216.0f32.to_bits() as u64);
    assert_eq!(run("var s: u64 = 0\n for i in 0..3 do s <- s + i end\n return s"), 3);
    assert_eq!(run("var x: f64 = 1_000.5\n return float.bits(x)"), 1000.5f64.to_bits());
}

#[test]
fn named_float_types_do_not_mix() {
    let src = "type Meter = f64\ntype Second = f64\nproc speed(d: Meter, t: Second) -> f64\n return d as f64 / t as f64\nend\nproc kmain(u: u64) -> u64 in boot\n var d: Meter = 100.0\n var t: Second = 8\n var two: Meter = d + d\n return float.bits(speed(two, t))\nend\n";
    assert_eq!(run_program(src), 25.0f64.to_bits());
    fails("type Meter = f64\ntype Second = f64\nproc kmain(info: u64) in boot\n var d: Meter = 1.0\n var t: Second = 2.0\n var x = d + t\nend\n", "needs two integers of the same type, found Meter and Second");
    fails("type Meter = f64\nproc kmain(info: u64) in boot\n var d: Meter = 1.0\n var x: f64 = d\nend\n", "expected f64, found Meter");
}

#[test]
fn statics_and_records_hold_floats() {
    let src = "record P\n x: f64\n y: f32\nend\nstatic table: [f64; 4] = [0.5, -1.25, 3.0, 1e2]\nstatic small: [f32; 2] = [0.1, 2.5]\nstatic one: f64 = 1.0\nstatic p: P\nproc kmain(u: u64) -> u64 in boot\n p.x <- table[1] * 4.0\n p.y <- small[0] + small[1]\n var s: f64 = 0.0\n for i in 0..4 do s <- s + table[i] end\n if p.x != -5.0 then return 1 end\n if p.y != 2.6 then return 2 end\n if s != 102.25 + one - 1.0 then return 3 end\n return float.bits(p.y as f64)\nend\n";
    assert_eq!(run_program(src), ((0.1f32 + 2.5f32) as f64).to_bits());
}

#[test]
fn flags_and_rounding_live_in_mxcsr() {
    let src = "proc kmain(u: u64) -> u64 in boot\n var r: u64 = float.rounding()\n float.clear_flags()\n var one: f64 = 1.0\n var ten: f64 = 10.0\n var q = one / ten\n var f = float.flags()\n float.set_rounding(3)\n var t = one / ten\n var r3 = float.rounding()\n float.set_rounding(0)\n float.clear_flags()\n var clean = float.flags()\n if float.bits(t) != float.bits(q) - 1 then return 99 end\n return r * 1000 + (f & 0x20) + r3 * 10 + clean\nend\n";
    assert_eq!(run_program(src), 32 + 30);
}

#[test]
fn checker_refuses_what_is_not_floating_point() {
    fails(&format!("proc f()\n var x: f64 = 1e400\nend\n{}", super::sema_tests::KMAIN), "literal does not fit f64");
    fails(&format!("proc f()\n var x: f32 = 1e39\nend\n{}", super::sema_tests::KMAIN), "literal does not fit f32");
    fails(&format!("proc f()\n var x: f64 = 1.5\n var y = x % 2.0\nend\n{}", super::sema_tests::KMAIN), "math_fmod");
    fails(&format!("proc f()\n var x: f64 = 1.5\n var y = x & x\nend\n{}", super::sema_tests::KMAIN), "& needs integers, found f64");
    fails(&format!("proc f()\n var x: f64 = 1.5\n var y = x << 1\nend\n{}", super::sema_tests::KMAIN), "shifts need integer operands");
    fails(&format!("proc f()\n var x: u64 = 1.5\nend\n{}", super::sema_tests::KMAIN), "expected u64, found f64");
    fails(&format!("proc f()\n var x: f64 = 1.5\n var y: f32 = x\nend\n{}", super::sema_tests::KMAIN), "expected f32, found f64");
    fails(&format!("proc f()\n var b = true\n var y = b as f64\nend\n{}", super::sema_tests::KMAIN), "cannot convert bool to f64 with as");
    fails(&format!("proc f()\n var x: secret f64 = 1.0\nend\n{}", super::sema_tests::KMAIN), "secret applies to integer and bool types");
    fails(&format!("proc f()\n var x = trust f64 5\nend\n{}", super::sema_tests::KMAIN), "trust converts to pointer or integer types");
    fails(&format!("proc f()\n var x: u64 = 5\n var y = float.sqrt(x)\nend\n{}", super::sema_tests::KMAIN), "float.sqrt needs a floating-point value, found u64");
    fails(&format!("proc f()\n float.frob()\nend\n{}", super::sema_tests::KMAIN), "unknown intrinsic float.frob");
    fails(&format!("static p : port@f32 = 0x60\n{}", super::sema_tests::KMAIN), "port@ cannot hold floating-point types");
    fails(&format!("proc f()\n var t: [f64; 4]\n var x: f64 = 1.0\n var y = t[x]\nend\n{}", super::sema_tests::KMAIN), "index must be an integer");
    fails(&format!("proc f()\n var x: f64 = 1.0\n var y = 0x1.8\nend\n{}", super::sema_tests::KMAIN), "needs an exponent p");
    fails(&format!("proc f()\n var x = 1.5f\nend\n{}", super::sema_tests::KMAIN), "bad number 1.5f");
}

#[test]
fn the_kernel_build_refuses_floating_point() {
    let kernel = |src: &str| {
        let mut id = 0;
        let prog = parse_source(src, "k.tmxl", &mut id).unwrap();
        check_kernel(&prog, Path::new("."))
    };
    for src in [
        "proc kmain(info: u64) in boot\n var x: f64 = 0.0\nend\n",
        "proc kmain(info: u64) in boot\n var x = 1.5\nend\n",
        "type Meter = f32\nproc kmain(info: u64) in boot\nend\n",
        "proc kmain(info: u64) in boot\n var x = float.flags()\nend\n",
    ] {
        assert_eq!(kernel(src).err().as_deref().map(|e| e.contains("floating point is only for programs")), Some(true), "{}", src);
        let mut id = 0;
        assert!(check(&parse_source(src, "k.tmxl", &mut id).unwrap(), Path::new(".")).is_ok(), "{}", src);
    }
    assert!(kernel("proc kmain(info: u64) in boot\n var x: u64 = 0x1e5\nend\n").is_ok());
}
