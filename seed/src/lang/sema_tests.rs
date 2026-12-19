//! Checker tests: the sketch passes, the space and context rules reject what they must.

use std::path::Path;

use super::sema::{Checked, check, check_for, check_with};
use crate::target::Target;
use super::types::Type;
use super::*;

fn check_src(src: &str) -> Result<Checked, String> {
    let mut id = 0;
    let prog = parse_source(src, "test.tmxl", &mut id)?;
    check(&prog, Path::new("."))
}

pub(super) fn ok(src: &str) -> Checked {
    check_src(src).unwrap_or_else(|e| panic!("{}", e))
}

pub(super) fn fails(src: &str, needle: &str) {
    match check_src(src) {
        Ok(_) => panic!("expected an error containing {:?}", needle),
        Err(e) => assert!(e.contains(needle), "error {:?} does not mention {:?}", e, needle),
    }
}

pub(super) const KMAIN: &str = "proc kmain(info: u64) in boot\nend\n";

#[test]
fn the_sketch_checks() {
    let src = r#"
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
    ticks <- ticks + size
    loop cpu.hlt() end
end
"#;
    let c = ok(src);
    assert_eq!(c.trust_count, 1);
    let info = c.records.iter().find(|r| r.name == "BootInfo").unwrap();
    assert_eq!(info.size, 28);
    assert_eq!(info.fields[2].offset, 16);
    assert_eq!(info.fields[3].offset, 20);
    assert_eq!(info.fields[4].offset, 24);
    assert_eq!(c.statics[2].size, 64);
    assert_eq!(c.blobs.len(), 1);
    assert_eq!(c.procs[c.entry.unwrap()].name, "kmain");
}

#[test]
fn constants_fold_and_depend() {
    let c = ok("const A: u64 = B * 2\nconst B: u64 = 21\nconst C: u8 = (A + 2) as u8\nstatic x: u64 = A\nproc kmain(i: u64) in boot\nend\n");
    assert_eq!(c.statics[0].init_bytes(), 42u64.to_le_bytes().to_vec());
    fails("const A: u64 = B\nconst B: u64 = A\n", "depends on itself");
    fails("const A: u8 = 300\n", "does not fit");
    fails("static x: u64 = 1\nconst A: u64 = x\n", "cannot be used in a constant");
}

#[test]
fn spaces_do_not_mix() {
    fails(
        &format!("proc f(p: phys@u32)\n    p^ <- 1\nend\n{}", KMAIN),
        "phys@ addresses cannot be dereferenced",
    );
    fails(
        &format!("proc f(p: mmio@u32)\n    var q: @u32 = p\nend\n{}", KMAIN),
        "expected @u32, found mmio@u32",
    );
    fails(
        &format!("proc f(p: @u32) -> u64\n    return p\nend\n{}", KMAIN),
        "expected u64, found @u32",
    );
    fails(
        &format!("static com: port@u64 = 0x3F8\nproc f()\n    x = com[0]\nend\n{}", KMAIN),
        "port@ accesses must be u8, u16 or u32",
    );
    ok(&format!("proc f(p: phys@u32) -> mmio@u32\n    return trust mmio@u32 p\nend\n{}", KMAIN));
    ok(&format!("proc f(p: @u32) -> u64\n    return trust u64 p\nend\n{}", KMAIN));
}

#[test]
fn contexts_follow_the_subset_rule() {
    fails(
        "proc sleepy() in thread\nend\nproc isr() in irq\n    sleepy()\nend\nproc kmain(i: u64) in boot\nend\n",
        "cannot call 'sleepy' (context thread) from context irq",
    );
    ok("proc shared() in any\nend\nproc isr() in irq\n    shared()\nend\nproc kmain(i: u64) in boot\n    shared()\nend\n");
    fails(
        "proc isr() in irq\nend\nproc kmain(i: u64) in boot\n    isr()\nend\n",
        "cannot call 'isr' (context irq) from context boot",
    );
    fails(
        "proc h() in irq\nend\nproc kmain(i: u64) in boot\n    var p: proc() = h\nend\n",
        "expected proc(), found proc() in irq",
    );
    ok("proc h() in irq\nend\nproc kmain(i: u64) in boot\n    var p: proc() in irq = h\nend\n");
    fails("proc kmain(i: u64)\nend\n", "kmain must take one parameter and run in boot");
}

#[test]
fn bindings_and_mutation() {
    fails(&format!("proc f()\n    x = 1\n    x <- 2\nend\n{}", KMAIN), "bound with '='");
    fails(&format!("proc f(a: u64)\n    a <- 2\nend\n{}", KMAIN), "parameter 'a' cannot be assigned");
    ok(&format!("proc f()\n    var x = 1\n    x <- 2\n    var y: u8\n    y <- 3\nend\n{}", KMAIN));
    fails(&format!("proc f()\n    x = 1\n    x = 2\nend\n{}", KMAIN), "already defined in this block");
    ok(&format!("proc f()\n    x = 1\n    if x == 1 then\n        x = 2\n    end\nend\n{}", KMAIN));
    fails(&format!("proc f()\n    break\nend\n{}", KMAIN), "enclosing loop");
    fails(&format!("proc f()\n    1 + 2\nend\n{}", KMAIN), "only calls can stand alone");
    fails(&format!("proc f() -> u64\n    return\nend\n{}", KMAIN), "return needs a value");
}

#[test]
fn literals_adapt_to_context() {
    ok(&format!("proc f(a: u8) -> bool\n    return a + 1 == 2 and 1 + a == 2\nend\n{}", KMAIN));
    fails(&format!("proc f(a: u8, b: u16) -> u16\n    return a + b\nend\n{}", KMAIN), "same type");
    fails(&format!("proc f(a: u8) -> u8\n    return a + 300\nend\n{}", KMAIN), "does not fit");
    ok(&format!("proc f(a: u64) -> u8\n    return (a >> 3) as u8\nend\n{}", KMAIN));
    fails(&format!("proc f(a: u64)\n    if a then end\nend\n{}", KMAIN), "condition must be bool");
}

#[test]
fn intrinsics_and_records() {
    ok(&format!(
        "record R\n    a: u8\n    b: u64\nend\nstatic r: R\nproc f() -> u64\n    r.a <- 1\n    cpu.hlt()\n    v = cpu.rdtsc()\n    mem.set(&r.a, 0, 1)\n    return r.b + v\nend\n{}",
        KMAIN
    ));
    fails(&format!("proc f()\n    cpu.frob()\nend\n{}", KMAIN), "unknown intrinsic");
    fails(&format!("record R\n    a: u8\nend\nstatic r: R\nproc f()\n    r.z <- 1\nend\n{}", KMAIN), "no field 'z'");
    fails("record A\n    b: B\nend\nrecord B\n    a: A\nend\n", "contains itself");
    let c = ok(&format!("record R\n    a: u8\n    align 4\n    b: u32\nend\nstatic arr: [R; 3]\n{}", KMAIN));
    assert_eq!(c.statics[0].size, 24);
}

#[test]
fn static_initializers() {
    let c = ok(&format!("static t: [u8; 4] = [1, 2]\nstatic s: str = \"hi\"\nstatic p: proc() = f\nproc f()\nend\n{}", KMAIN));
    assert_eq!(c.statics[0].init_bytes(), vec![1, 2, 0, 0]);
    assert!(matches!(c.statics[1].init, super::sema::StaticInit::Blob(0)));
    assert!(matches!(c.statics[2].init, super::sema::StaticInit::Proc(0)));
    fails("static t: [u8; 1] = [1, 2]\n", "holds");
    fails("static t: [u8; 2] = 5\n", "initialized with [a, b, c]");
}

impl super::sema::StaticInfo {
    fn init_bytes(&self) -> Vec<u8> {
        match &self.init {
            super::sema::StaticInit::Bytes(b) => b.clone(),
            _ => Vec::new(),
        }
    }
}

#[test]
fn handlers_are_checked() {
    ok(&format!("record F\n a: u64\nend\nhandler h at 32 (f: @F)\n f.a <- cpu.cr2()\nend\n{}", KMAIN));
    fails(&format!("record F\n a: u64\nend\nhandler h at 300 (f: @F)\nend\n{}", KMAIN), "0 to 255");
    fails(&format!("record F\n a: u64\nend\nhandler h at 3 (f: @F)\nend\nhandler g at 3 (f: @F)\nend\n{}", KMAIN), "already has a handler");
    fails(&format!("handler h at 3 (f: u64)\nend\n{}", KMAIN), "pointer to the frame record");
    fails(&format!("record F\n a: u64\nend\nproc slow() in thread\nend\nhandler h at 3 (f: @F)\n slow()\nend\n{}", KMAIN), "from context irq");
    fails(&format!("static kernel_end: u64\n{}", KMAIN), "already defined");
}

#[test]
fn literal_pointers_only_in_initializers() {
    ok(&format!("static p: @u32 = 0x1000\nproc f(q: @u32) -> bool\n    return q == 0\nend\n{}", KMAIN));
    fails(&format!("proc f() -> @u32\n    return 0x1000\nend\n{}", KMAIN), "only in static and constant initializers");
    ok(&format!("proc f() -> @u32\n    return trust @u32 0x1000\nend\n{}", KMAIN));
}

#[test]
fn frame_pointers_stay_in_their_frame() {
    ok(&format!("proc f(p: @u8) -> u8\n    return p^\nend\nproc g() -> u8\n    var buf: [u8; 4]\n    buf[1] <- 7\n    q = &buf[1]\n    return f(q) + f(&buf[0])\nend\n{}", KMAIN));
    fails(&format!("static keep: @u8\nproc g()\n    var buf: [u8; 4]\n    keep <- &buf[0]\nend\n{}", KMAIN), "cannot be stored outside the frame");
    fails(&format!("record R\n p: @u8\nend\nstatic r: R\nproc g()\n    var x: u8 = 1\n    r.p <- &x\nend\n{}", KMAIN), "cannot be stored outside the frame");
    fails(&format!("proc g() -> @u8\n    var x: u8 = 1\n    return &x\nend\n{}", KMAIN), "cannot be returned");
    fails(&format!("proc g()\n    var x: u8 = 1\n    var p: @u8 = &x\nend\n{}", KMAIN), "expected @u8, found frame@u8");
    ok(&format!("proc g()\n    var x: u8 = 1\n    var p: frame@u8 = &x\n    p^ <- 2\n    var q = &x\n    q <- &x\nend\n{}", KMAIN));
    ok(&format!("proc g() -> @u8\n    var x: u8 = 1\n    return trust @u8 &x\nend\n{}", KMAIN));
    let c = ok(&format!("proc f(p: @u8)\nend\nproc g()\n    var x: u8 = 1\n    f(&x)\n    f(&x)\nend\n{}", KMAIN));
    assert_eq!(c.frame_escapes, 2);
}

#[test]
fn secret_types_resolve_and_display() {
    ok(&format!("proc f(p: @secret u8) -> secret u8\n    return p^\nend\nproc g(q: secret@u8) -> secret u8\n    return f(q)\nend\n{}", KMAIN));
    ok(&format!("record K\n    k: secret u64\n    b: [secret u8; 32]\nend\nstatic key: K\nstatic flag: secret bool = true\nstatic t: [secret u8; 4] = [1, 2]\n{}", KMAIN));
    fails(&format!("proc f(k: secret u8) -> u8\n    return k\nend\n{}", KMAIN), "expected u8, found secret u8");
    fails(&format!("proc f(p: secret@u8) -> u64\n    return p\nend\n{}", KMAIN), "expected u64, found secret@u8");
    fails(&format!("proc f(p: mmio@secret u32) -> u64\n    return p\nend\n{}", KMAIN), "expected u64, found mmio@secret u32");
    fails(&format!("proc f()\n    var k: secret u64 = 1\n    var p: @u64 = &k\nend\n{}", KMAIN), "expected @u64, found frame@secret u64");
    fails(&format!("proc f(k: secret str)\nend\n{}", KMAIN), "secret applies to integer and bool types");
    fails(&format!("record R\n    a: u8\nend\nproc f(p: secret@R)\nend\n{}", KMAIN), "secret applies to integer and bool types");
    fails(&format!("proc f(k: secret secret u8)\nend\n{}", KMAIN), "secret applies to integer and bool types");
    fails(&format!("proc f(p: secret@u16be)\nend\n{}", KMAIN), "secret@ cannot hold big-endian types");
    fails(&format!("proc f(k: secret u32be)\nend\n{}", KMAIN), "value type");
    fails(&format!("proc f()\n    var k: secret u8 = 300\nend\n{}", KMAIN), "literal 300 does not fit u8");
}

#[test]
fn secret_labels_propagate() {
    ok(&format!("proc f(k: secret u64, x: u64) -> secret u64\n    return (k + x xor 3) << x\nend\n{}", KMAIN));
    fails(&format!("proc f(k: secret u64, x: u64) -> u64\n    return k * x\nend\n{}", KMAIN), "expected u64, found secret u64");
    fails(&format!("proc f(k: u64, x: secret u8) -> u64\n    return k >> x\nend\n{}", KMAIN), "expected u64, found secret u64");
    fails(&format!("proc f(k: secret u8) -> bool\n    return k == 1\nend\n{}", KMAIN), "expected bool, found secret bool");
    fails(&format!("proc f(k: secret u8) -> u32\n    return k as u32\nend\n{}", KMAIN), "expected u32, found secret u32");
    fails(&format!("proc f(k: secret u8) -> u8\n    return -k\nend\n{}", KMAIN), "expected u8, found secret u8");
    fails(&format!("proc f(k: secret u8) -> u8\n    return ~k\nend\n{}", KMAIN), "expected u8, found secret u8");
    fails(&format!("proc f(b: secret bool) -> bool\n    return not b\nend\n{}", KMAIN), "expected bool, found secret bool");
    fails(&format!("proc f(k: u8) -> u8\n    return k as secret u8\nend\n{}", KMAIN), "expected u8, found secret u8");
    ok(&format!("proc f(b: secret bool, k: secret u8) -> secret bool\n    return not b == (k < 3)\nend\n{}", KMAIN));
    fails(
        &format!("proc f(k: secret u8, x: u16) -> secret u8\n    return k + x\nend\n{}", KMAIN),
        "+ needs two integers of the same type, found secret u8 and u16",
    );
    fails(&format!("static key: [secret u8; 4]\nproc f() -> u8\n    return key[1]\nend\n{}", KMAIN), "expected u8, found secret u8");
    fails(&format!("static k: secret u64\nproc f() -> @u64\n    return &k\nend\n{}", KMAIN), "expected @u64, found secret@u64");
    fails(&format!("record K\n    k: secret u32\nend\nproc f(p: @K) -> u32\n    return p.k\nend\n{}", KMAIN), "expected u32, found secret u32");
}

#[test]
fn secret_values_cannot_leak_time() {
    fails(&format!("proc f(k: secret u8)\n    if k == 0 then end\nend\n{}", KMAIN), "secret values cannot steer control flow");
    fails(&format!("proc f(k: secret u8)\n    if false then\n    elif k == 0 then\n    end\nend\n{}", KMAIN), "secret values cannot steer control flow");
    fails(&format!("proc f(b: secret bool)\n    while b do end\nend\n{}", KMAIN), "secret values cannot steer control flow");
    fails(&format!("proc f(b: secret bool, c: bool) -> bool\n    return c and b\nend\n{}", KMAIN), "secret values cannot steer control flow");
    fails(&format!("proc f(b: secret bool, c: bool) -> bool\n    return b or c\nend\n{}", KMAIN), "secret values cannot steer control flow");
    fails(&format!("proc f(n: secret u64)\n    for i in 0 .. n do end\nend\n{}", KMAIN), "secret values cannot bound a loop");
    fails(&format!("proc f(n: secret u64)\n    for i in n .. 10 do end\nend\n{}", KMAIN), "secret values cannot bound a loop");
    fails(&format!("static t: [u8; 256]\nproc f(k: secret u8) -> u8\n    return t[k]\nend\n{}", KMAIN), "secret values cannot index memory");
    fails(&format!("proc f(p: @u32, k: secret u64)\n    p[k] <- 1\nend\n{}", KMAIN), "secret values cannot index memory");
    fails(
        &format!("proc f(k: secret u64, x: u64) -> secret u64\n    return k / x\nend\n{}", KMAIN),
        "division by or of a secret value is not constant-time",
    );
    fails(
        &format!("proc f(k: secret u64, x: u64) -> secret u64\n    return x % k\nend\n{}", KMAIN),
        "division by or of a secret value is not constant-time",
    );
    fails(&format!("proc g(x: u64)\nend\nproc f(k: secret u64)\n    g(k)\nend\n{}", KMAIN), "expected u64, found secret u64");
    fails(&format!("proc f(k: secret u8)\n    cpu.wrmsr(k as u32, 0)\nend\n{}", KMAIN), "expected u32, found secret u32");
    fails(&format!("const A: secret u64 = 5\nconst B: u64 = A\n{}", KMAIN), "expected u64, found secret u64");
}

#[test]
fn secret_hand_overs_are_counted() {
    let c = ok(&format!(
        "static buf: [u8; 4]\nproc f(k: secret u8)\n    var x: u8 = k\n    x <- k + 1\n    buf[0] <- k\n    var s: secret u8 = x\n    s <- 7\n    y = k\nend\n{}",
        KMAIN
    ));
    assert_eq!((c.secret_stores, c.secret_escapes, c.declassify_count), (3, 0, 0));
    let c = ok(&format!(
        "static key: [secret u8; 32]\nstatic out: [u8; 32]\nproc take(p: @u8)\nend\nproc f()\n    mem.copy(&out[0], &key[0], 32)\n    take(&key[1])\n    var tmp: [secret u8; 4]\n    take(&tmp[0])\nend\n{}",
        KMAIN
    ));
    assert_eq!((c.secret_escapes, c.frame_escapes, c.secret_stores), (3, 1, 0));
    let c = ok(&format!(
        "proc g(k: secret u64, p: secret@u8)\nend\nproc f(x: u64)\n    var tmp: [secret u8; 4]\n    g(x, &tmp[0])\nend\n{}",
        KMAIN
    ));
    assert_eq!((c.secret_escapes, c.frame_escapes, c.secret_stores), (0, 1, 0));
    fails(&format!("proc g(p: secret@u8)\nend\nproc f(q: @u8)\n    g(q)\nend\n{}", KMAIN), "expected secret@u8, found @u8");
    fails(&format!("proc f(p: secret@u8)\n    var q: @u8 = p\nend\n{}", KMAIN), "expected @u8, found secret@u8");
}

#[test]
fn trust_declassifies_secret_values() {
    let c = ok(&format!(
        "proc f(k: secret u64, b: secret bool, p: @u8) -> u64\n    x = trust u64 (k xor 5)\n    y = trust u8 (b as u8)\n    z = trust u64 p\n    if x == 0 and y == 1 then return z end\n    return x\nend\n{}",
        KMAIN
    ));
    assert_eq!((c.declassify_count, c.trust_count), (2, 3));
    fails(&format!("proc f(b: secret bool) -> u8\n    return trust u8 b\nend\n{}", KMAIN), "trust cannot convert secret bool");
    fails(&format!("proc f(k: u64) -> secret u64\n    return trust secret u64 k\nend\n{}", KMAIN), "trust converts to pointer or integer types");
    ok(&format!("proc f(p: @u8) -> secret@u8\n    return trust secret@u8 p\nend\n{}", KMAIN));
}

#[test]
fn secret_constants_fold_and_proc_types_compare_structurally() {
    let c = ok(&format!("const K: secret u64 = 5\nproc f() -> secret u64\n    return K * 2 + 1\nend\n{}", KMAIN));
    assert!(c.consts.values().any(|v| *v == 11));
    fails(&format!("const K: secret u64 = 5\nproc f() -> u64\n    return K * 2\nend\n{}", KMAIN), "expected u64, found secret u64");
    ok(&format!(
        "proc f(k: secret u64) -> secret u64\n    return k\nend\nstatic h: proc(secret u64) -> secret u64 = f\nproc g()\n    var p: proc(secret u64) -> secret u64 = f\nend\n{}",
        KMAIN
    ));
    fails(&format!("proc f(k: secret u64)\nend\nproc g()\n    var p: proc(u64) = f\nend\n{}", KMAIN), "expected proc(u64), found proc(secret u64)");
    fails(&format!("proc f(k: u64)\nend\nproc g()\n    var p: proc(secret u64) = f\nend\n{}", KMAIN), "expected proc(secret u64), found proc(u64)");
}

const SHAPE: &str = "record Pair
    a: u64
    b: u64
end
union Shape
    Circle: u64
    Rect: @Pair
    Empty
end
union Bit
    Zero
    One
end
record Holder
    s: Shape
end
static shape: Shape
static pair: Pair
static holder: Holder
static shapes: [Shape; 3]
";

fn with_shape(body: &str) -> String {
    format!("{}{}{}", SHAPE, body, KMAIN)
}

#[test]
fn unions_declare_and_lay_out() {
    let c = ok(&with_shape("static sizes: u64 = sizeof(Shape) * 100 + sizeof(Bit)\n"));
    assert_eq!(c.unions.len(), 2);
    assert_eq!((c.unions[0].name.as_str(), c.unions[0].size, c.unions[1].size), ("Shape", 16, 8));
    let cases: Vec<(&str, bool)> = c.unions[0].cases.iter().map(|(n, t)| (n.as_str(), t.is_some())).collect();
    assert_eq!(cases, [("Circle", true), ("Rect", true), ("Empty", false)]);
    let size = |name: &str| c.statics.iter().find(|s| s.name == name).unwrap().size;
    assert_eq!((size("shape"), size("holder"), size("shapes")), (16, 16, 48));
    assert_eq!(c.statics.iter().find(|s| s.name == "sizes").unwrap().init_bytes(), 1608u64.to_le_bytes().to_vec());
    fails("record R\n    a: u8\nend\nunion R\n    A\nend\n", "type 'R' is already defined");
    fails("union u8\n    A\nend\n", "type 'u8' is already defined");
    fails("union str\n    A\nend\n", "type 'str' is already defined");
    fails("union U\n    A\nend\nunion U\n    B\nend\n", "type 'U' is already defined");
    fails("union U\n    A\n    B: u8\n    A: u16\nend\n", "test.tmxl:1: duplicate case 'A' in union 'U'");
    fails(&with_shape("union U\n    A: Pair\nend\n"), "union payloads must be value types; use a pointer");
    fails("union U\n    A: [u8; 4]\nend\n", "test.tmxl:1: union payloads must be value types; use a pointer");
    fails("union U\n    A: u16be\nend\n", "union payloads must be value types; use a pointer");
    fails("union U\n    A: U\nend\n", "union payloads must be value types; use a pointer");
    fails("union U\n    A: Nope\nend\n", "unknown type 'Nope'");
    fails("union U\n    A: secret U\nend\n", "secret applies to integer and bool types");
    ok(&format!("union U\n    A: secret u64\n    B: proc(u8) -> bool\n    C: str\n    D: @U\n    E: frame@u8\nend\n{}", KMAIN));
    fails(&with_shape("proc g(s: Shape)\nend\n"), "parameter 's' must have a value type");
    fails(&with_shape("proc g() -> Shape\nend\n"), "procedures can only return value types");
    fails(&with_shape("const C: Shape = 0\n"), "constants must have a value type");
    fails(&with_shape("proc g(p: @Shape) -> u64\n    return p\nend\n"), "expected u64, found @Shape");
}

#[test]
fn union_literals_go_to_places_of_their_union() {
    ok(&with_shape(
        "proc g(p: @Shape, q: @Holder, x: u64)\n    shape <- Shape.Circle(x + 1)\n    shape <- Shape.Rect(&pair)\n    p^ <- Shape.Empty\n    q.s <- Shape.Circle(2)\n    holder.s <- Shape.Empty\n    shapes[x] <- Shape.Rect(trust @Pair 0x1000)\n    var s: Shape\n    s <- Shape.Circle(0)\n    var b: Bit\n    b <- Bit.One\nend\n",
    ));
    let lit = |stmt: &str| with_shape(&format!("proc g(x: u64) -> u64\n    var s: Shape\n    {}\n    return 0\nend\nproc h(v: u64)\nend\n", stmt));
    fails(&lit("s <- Shape.Square"), "test.tmxl:23: union 'Shape' has no case 'Square'");
    fails(&lit("s <- Shape.Square(1)"), "union 'Shape' has no case 'Square'");
    fails(&lit("s <- Shape.Circle"), "case 'Circle' takes a payload");
    fails(&lit("s <- Shape.Circle()"), "case 'Circle' takes a payload");
    fails(&lit("s <- Shape.Circle(1, 2)"), "case 'Circle' takes a payload");
    fails(&lit("s <- Shape.Empty(1)"), "case 'Empty' takes no payload");
    fails(&lit("s <- Shape.Empty()"), "case 'Empty' takes no payload");
    fails(&lit("s <- Shape.Circle(true)"), "expected u64, found bool");
    fails(&lit("s <- Shape.Rect(&x)"), "expected @Pair, found frame@u64");
    let misplaced = "a union value can only be assigned to a place of its type";
    for stmt in [
        "y = Shape.Empty",
        "var t: Shape = Shape.Empty",
        "var n: u64 = Shape.Circle(1)",
        "var n: u64\n    n <- Shape.Empty",
        "s <- Bit.One",
        "return Shape.Empty",
        "h(Shape.Empty)",
        "Shape.Circle(1)",
        "p = &Shape.Empty",
        "if Shape.Empty is Empty then end",
        "y = Shape.Square",
    ] {
        fails(&lit(stmt), misplaced);
    }
    fails(&with_shape("static t: Shape = Shape.Empty\n"), misplaced);
    fails(&with_shape("const C: u64 = Shape.Empty\n"), misplaced);
    ok(&with_shape("proc g(Shape: @Pair) -> u64\n    return Shape.a\nend\n"));
    fails(&lit("var Shape: u64 = 1\n    y = Shape.Circle"), "u64 has no fields");
    fails(&lit("s <- shape"), "records and arrays cannot be assigned as a whole");
    fails(&lit("y = shape"), "a value is needed here, found Shape");
    fails(&lit("h(shape)"), "a value is needed here, found Shape");
    fails(&lit("y = shape.Circle"), "payloads are read with match");
    fails(&lit("shape.Circle <- 1"), "payloads are read with match");
    fails(&with_shape("proc g(p: @Shape) -> u64\n    return p.Circle\nend\n"), "payloads are read with match");
    fails(&with_shape("proc g(p: port@Shape)\n    p^ <- Shape.Empty\nend\n"), "port@ accesses must be u8, u16 or u32, found Shape");
    fails(&with_shape("proc g(p: phys@Shape)\n    p^ <- Shape.Empty\nend\n"), "phys@ addresses cannot be dereferenced");
    let frame = "union F\n    P: frame@u8\nend\nstatic f: F\n";
    fails(&format!("{}proc g()\n    var x: u8 = 1\n    f <- F.P(&x)\nend\n{}", frame, KMAIN), "cannot be stored outside the frame");
    ok(&format!("{}proc g()\n    var x: u8 = 1\n    var l: F\n    l <- F.P(&x)\nend\n{}", frame, KMAIN));
    fails(&lit("s <- Shape.Circle(k)").replace("x: u64) -> u64", "x: u64, k: secret u64) -> u64"), "expected u64, found secret u64");
}

#[test]
fn match_covers_every_case() {
    let c = ok(&with_shape(
        "proc g(p: @Shape) -> u64\n    var n: u64 = 0\n    match shape\n    case Circle(r) then\n        n <- r + 1\n    case Rect(q) then\n        n <- q.a\n    case Empty then\n    end\n    match p\n    case Circle(r) then n <- r\n    else\n        var s: Shape\n        match &s\n        case Empty then\n        else\n        end\n    end\n    match holder.s\n    case Rect(p) then return p.b\n    else\n    end\n    match shapes[1]\n    case Circle(x) then\n    case Rect(y) then\n    case Empty then\n    end\n    return n\nend\n",
    ));
    assert_eq!((c.match_slots.len(), c.arm_slots.len()), (5, 6));
    let g = c.procs.iter().find(|p| p.name == "g").unwrap();
    assert_eq!(g.locals.iter().filter(|l| l.name.starts_with("match.")).count(), 5);
    assert!(g.locals.iter().any(|l| l.name == "r" && l.ty == super::types::Type::u64() && !l.mutable));
    let m = |subject: &str, arms: &str| {
        with_shape(&format!(
            "proc g(x: u64, mp: mmio@Shape, pp: phys@Shape, port: port@Shape, pp2: @@Shape) -> u64\n    match {}\n{}    end\n    return 0\nend\n",
            subject, arms
        ))
    };
    let all = "    case Circle(r) then\n    case Rect(p) then\n    case Empty then\n";
    ok(&m("pp2^", all));
    ok(&m("mp^", all));
    fails(&m("x", all), "test.tmxl:23: a binding needs a union case");
    fails(&m("pair", all), "match needs a union, an integer, a bool or a pointer to a union, found Pair");
    fails(&m("mp", all), "match needs a union, an integer, a bool or a pointer to a union, found mmio@Shape");
    fails(&m("pp2", all), "match needs a union, an integer, a bool or a pointer to a union, found @@Shape");
    fails(&m("shape", "    case Circle, 5 then
    else
"), "test.tmxl:23: expected a case name");
    fails(&m("shape", "    case Circle .. Rect then
    else
"), "test.tmxl:23: expected a case name");
    fails(&m("pp", all), "phys@ addresses cannot be dereferenced; map them first");
    fails(&m("port^", all), "port@ accesses must be u8, u16 or u32, found Shape");
    fails(&m("Shape.Empty", all), "a union value can only be assigned to a place of its type");
    fails(&m("shape", "    case Circle then\n    case Square then\n"), "test.tmxl:24: union 'Shape' has no case 'Square'");
    fails(&m("shape", "    case Circle then\n    case Rect then\n    case Circle(r) then\n"), "test.tmxl:25: case 'Circle' is matched twice");
    fails(&m("shape", "    case Empty(e) then\n"), "test.tmxl:23: case 'Empty' has no payload to bind");
    fails(&m("shape", "    case Empty then\n"), "test.tmxl:22: match does not cover case 'Circle'");
    fails(&m("shape", "    case Circle then\n    case Empty then\n"), "test.tmxl:22: match does not cover case 'Rect'");
    fails(&m("shape", &format!("{}    else\n", all)), "test.tmxl:22: else is unreachable: every case is covered");
    ok(&m("shape", "    case Rect then\n    else\n        return 1\n"));
    fails(&m("shape", "    case Circle(r) then\n        r <- 1\n    else\n"), "'r' was bound with '=' and cannot change; declare it with var");
    fails(
        &m("shape", "    case Circle(r) then\n    else\n    end\n    y = r\n    match shape\n    case Empty then\n    else\n"),
        "unknown name 'r'",
    );
    ok(&m("shape", "    case Circle(x) then\n        y = x + 1\n    case Rect(x) then\n        y = x.a\n    else\n"));
    fails(&m("shape", "    case Circle(r) then\n        if r then end\n    else\n"), "condition must be bool, found u64");
}

#[test]
fn is_tests_one_case() {
    ok(&with_shape(
        "proc g(p: @Shape) -> bool\n    var s: Shape\n    if shape is Circle and not (p is Empty) then\n        return (s is Rect) as u64 == 1\n    end\n    return (&s) is Empty or holder.s is Circle or shapes[2] is Rect\nend\n",
    ));
    let is = |e: &str| with_shape(&format!("proc g(x: u64, pp: phys@Shape) -> bool\n    return {}\nend\n", e));
    fails(&is("x is Circle"), "is needs a union or a pointer to one, found u64");
    fails(&is("pair is Circle"), "is needs a union or a pointer to one, found Pair");
    fails(&is("pp is Circle"), "phys@ addresses cannot be dereferenced; map them first");
    fails(&is("shape is Square"), "test.tmxl:22: union 'Shape' has no case 'Square'");
    fails(&is("(shape is Circle) as u64"), "expected bool, found u64");
    fails(&with_shape("proc g() -> u64\n    return shape is Circle\nend\n"), "expected u64, found bool");
}

const NAMED: &str = "type Blob = u64
type ProcIx = u64
type Small = u8
type Off = i32
";

fn with_named(body: &str) -> String {
    format!("{}{}{}", NAMED, body, KMAIN)
}

#[test]
fn named_types_declare_and_resolve() {
    use super::types::{Base, IntKind};
    let c = ok(&with_named(
        "static b: Blob = 7\nstatic s: [Small; 3] = [1, 2]\nconst N: Blob = 4\nstatic t: [u8; N]\nrecord R\n    blob: Blob\n    small: Small\nend\nstatic r: R\nstatic sizes: u64 = sizeof(Blob) * 100 + sizeof(Small) * 10 + sizeof(R)\nunion U\n    A: Blob\n    B: secret Small\nend\nstatic kbd: port@Small = 0x60\nproc g(k: secret Blob, f: proc(Blob) -> Small) -> Small\n    return kbd[0]\nend\n",
    ));
    let named: Vec<(&str, Base)> = c.named.iter().map(|(n, k)| (n.as_str(), *k)).collect();
    let int = Base::Int;
    assert_eq!(named, [("Blob", int(IntKind::U64)), ("ProcIx", int(IntKind::U64)), ("Small", int(IntKind::U8)), ("Off", int(IntKind::I32))]);
    let st = |name: &str| c.statics.iter().find(|s| s.name == name).unwrap();
    assert_eq!(st("b").init_bytes(), 7u64.to_le_bytes().to_vec());
    assert_eq!(st("b").ty, super::types::Type::Named(0, Base::Int(IntKind::U64)));
    assert_eq!(st("s").init_bytes(), vec![1, 2, 0]);
    assert_eq!((st("t").size, st("r").size), (4, 9));
    assert_eq!(st("sizes").init_bytes(), 819u64.to_le_bytes().to_vec());
    for name in ["u8", "bool", "str"] {
        fails(&format!("type {} = u64\n", name), &format!("test.tmxl:1: type '{}' is already defined", name));
    }
    fails("type B = u64\ntype B = u8\n", "test.tmxl:2: type 'B' is already defined");
    fails("type B = u64\nrecord B\n    a: u8\nend\n", "test.tmxl:2: type 'B' is already defined");
    fails("type B = u64\nunion B\n    A\nend\n", "test.tmxl:2: type 'B' is already defined");
    fails("record B\n    a: u8\nend\ntype B = u64\n", "test.tmxl:1: type 'B' is already defined");
    for base in ["bool", "u16be", "u32be", "str", "Blob", "R", "Nope", "@u8", "secret u64", "[u8; 4]", "proc()"] {
        fails(
            &format!("type Blob = u64\nrecord R\n    a: u8\nend\ntype B = {}\n", base),
            "test.tmxl:5: a named type needs an integer or floating-point base type",
        );
    }
    fails(&with_named("proc g(x: Blobb)\nend\n"), "unknown type 'Blobb'");
    fails(&with_named("proc g(k: secret secret Blob)\nend\n"), "secret applies to integer and bool types");
    fails(&with_named("static p: port@Blob = 0x60\nproc g() -> Blob\n    return p[0]\nend\n"), "port@ accesses must be u8, u16 or u32, found Blob");
}

#[test]
fn named_types_are_kept_apart() {
    fails(&with_named("proc g(b: Blob) -> u64\n    return b\nend\n"), "test.tmxl:6: expected u64, found Blob");
    fails(&with_named("proc g(x: u64) -> Blob\n    return x\nend\n"), "test.tmxl:6: expected Blob, found u64");
    fails(&with_named("proc g(b: Blob) -> ProcIx\n    return b\nend\n"), "expected ProcIx, found Blob");
    fails(&with_named("proc g(b: Blob, x: u64) -> Blob\n    return b + x\nend\n"), "+ needs two integers of the same type, found Blob and u64");
    fails(&with_named("proc g(s: Small, b: u8) -> Small\n    return s & b\nend\n"), "& needs two integers of the same type, found Small and u8");
    fails(&with_named("proc g(b: Blob, p: ProcIx) -> bool\n    return b == p\nend\n"), "cannot compare Blob with ProcIx");
    fails(&with_named("proc g(b: Blob, x: u64) -> bool\n    return x < b\nend\n"), "cannot compare u64 with Blob");
    fails(&with_named("proc h(p: ProcIx)\nend\nproc g(b: Blob)\n    h(b)\nend\n"), "expected ProcIx, found Blob");
    fails(&with_named("proc g(b: Blob)\n    var x: u64 = b\nend\n"), "expected u64, found Blob");
    fails(&with_named("proc g(b: Blob)\n    var x: u64 = 0\n    x <- b\nend\n"), "expected u64, found Blob");
    fails(&with_named("static s: Blob\nproc g(x: u64)\n    s <- x\nend\n"), "expected Blob, found u64");
    fails(&with_named("const C: Blob = 5\nconst D: u64 = C\n"), "expected u64, found Blob");
    fails(&with_named("proc g(b: Blob)\n    cpu.set_cr3(b)\nend\n"), "expected u64, found Blob");
    fails(&with_named("union U\n    A: Blob\nend\nstatic u: U\nproc g(x: u64)\n    u <- U.A(x)\nend\n"), "expected Blob, found u64");
    fails(&with_named("proc g(b: Blob) -> bool\n    return b\nend\n"), "expected bool, found Blob");
    fails(&with_named("proc g(b: Blob)\n    if b then end\nend\n"), "condition must be bool, found Blob");
    fails(&with_named("proc g(f: proc(Blob))\n    var h: proc(u64) = f\nend\n"), "expected proc(u64), found proc(Blob)");
    fails(&with_named("proc g(p: @Blob) -> @u64\n    return p\nend\n"), "expected @u64, found @Blob");
    fails(&with_named("proc g(a: Blob, b: Blob) -> u64\n    return a + b\nend\n"), "expected u64, found Blob");
    let c = ok(&with_named(
        "proc g(a: Blob, b: Blob) -> Blob\n    c = a + b * a - (b / a) % b\n    d = (c << 2) >> 1 & a | b xor c\n    return -d + ~c\nend\nproc h(a: Blob, b: Blob) -> bool\n    return a == b or a != b and a < b or a <= b or a > b or a >= b\nend\n",
    ));
    let g = c.procs.iter().find(|p| p.name == "g").unwrap();
    assert!(g.locals.iter().all(|l| l.ty == super::types::Type::Named(0, super::types::Base::Int(super::types::IntKind::U64))));
}

#[test]
fn literals_adapt_to_named_types() {
    ok(&with_named(
        "proc h(b: Blob) -> Blob\n    return b\nend\nproc g(b: Blob, s: Small) -> bool\n    var c: Blob = 5\n    c <- c + 1\n    d = 1 + b\n    h(7)\n    return b == 0 and 3 < b and s + 1 == 2 and h(c) == d\nend\nproc k() -> Off\n    return -5\nend\n",
    ));
    fails(&with_named("proc g()\n    var s: Small = 300\nend\n"), "literal 300 does not fit u8");
    fails(&with_named("proc g(s: Small) -> Small\n    return s + 256\nend\n"), "literal 256 does not fit u8");
    fails(&with_named("proc g(o: Off) -> Off\n    return o + 0x80000000\nend\n"), "literal 2147483648 does not fit i32");
    fails(&with_named("proc g() -> Blob\n    x = 5\n    return x\nend\n"), "expected Blob, found u64");
    let c = ok(&with_named("const A: Small = 250\nconst B: Small = A + 10\nstatic s: u8 = B as u8\nstatic o: Off = -1\nstatic n: Small = ~A\n"));
    let st = |name: &str| c.statics.iter().find(|s| s.name == name).unwrap().init_bytes();
    assert_eq!((st("s"), st("o"), st("n")), (vec![4], vec![0xFF; 4], vec![5]));
}

#[test]
fn as_and_trust_convert_named_types() {
    ok(&with_named(
        "proc g(b: Blob, x: u64, s: Small, o: Off) -> u64\n    var p: ProcIx = b as ProcIx\n    var c: Blob = x as Blob\n    var t: Small = b as Small\n    var w: Blob = s as Blob\n    var n: Off = x as Off\n    var f: Blob = true as Blob\n    return b as u64 + p as u64 + (o as i64) as u64 + w as u64\nend\n",
    ));
    let c = ok(&with_named(
        "const A: Blob = 0x1FF\nconst N: Off = 0xFFFFFFFF as Off\nstatic s: Small = A as Small\nstatic m: i64 = N as i64\nstatic w: Blob = trust Blob 0x1234\n",
    ));
    let st = |name: &str| c.statics.iter().find(|s| s.name == name).unwrap().init_bytes();
    assert_eq!((st("s"), st("m"), st("w")), (vec![0xFF], vec![0xFF; 8], 0x1234u64.to_le_bytes().to_vec()));
    let c = ok(&with_named(
        "proc g(p: @u8, b: Blob, k: secret Blob) -> Blob\n    x = trust Blob p\n    y = trust @u8 b\n    z = trust u64 b\n    w = trust Blob k\n    return x + w\nend\n",
    ));
    assert_eq!((c.trust_count, c.declassify_count), (4, 1));
    fails(&with_named("proc g(b: Blob) -> secret Blob\n    return trust secret Blob b\nend\n"), "trust converts to pointer or integer types");
    fails(&with_named("proc g(b: Blob) -> @u8\n    return b as @u8\nend\n"), "as only converts to integer and floating-point types; use trust for pointers");
    fails(&with_named("proc g(p: @u8) -> Blob\n    return p as Blob\nend\n"), "cannot convert @u8 with as");
}

#[test]
fn named_values_index_shift_and_count() {
    ok(&with_named(
        "static table: [u64; 8]\nproc g(b: Blob, s: Small, p: @u32, o: Off) -> u64\n    table[b] <- 1\n    table[s] <- p[o] as u64\n    x = table[b + 1] << s\n    y = b >> s\n    for i in b .. b + 3 do table[i] <- 0 end\n    for j in 0 as Blob .. 4 do table[j] <- 1 end\n    return x + y as u64\nend\n",
    ));
    fails(&with_named("proc g(b: Blob)\n    for i in 0 .. b do end\nend\n"), "expected u64, found Blob");
}

#[test]
fn secret_named_types_follow_both_rules() {
    ok(&with_named("proc g(k: secret Blob, b: Blob) -> secret Blob\n    return (k + b) xor 3 << b\nend\n"));
    fails(&with_named("proc g(k: secret Blob) -> Blob\n    return k\nend\n"), "expected Blob, found secret Blob");
    fails(&with_named("proc g(k: secret Blob) -> secret u64\n    return k\nend\n"), "expected secret u64, found secret Blob");
    fails(
        &with_named("proc g(k: secret Blob, x: secret u64) -> secret Blob\n    return k + x\nend\n"),
        "+ needs two integers of the same type, found secret Blob and secret u64",
    );
    fails(&with_named("proc g(k: secret Blob)\n    if k == 0 then end\nend\n"), "secret values cannot steer control flow");
    fails(&with_named("static t: [u8; 4]\nproc g(k: secret Blob) -> u8\n    return t[k]\nend\n"), "secret values cannot index memory");
    fails(
        &with_named("proc g(k: secret Blob, b: Blob) -> secret Blob\n    return k / b\nend\n"),
        "division by or of a secret value is not constant-time",
    );
    fails(&with_named("proc g(k: secret Blob)\n    for i in k .. k do end\nend\n"), "secret values cannot bound a loop");
    fails(&with_named("proc g(p: secret@Blob) -> u64\n    return p\nend\n"), "expected u64, found secret@Blob");
    fails(&with_named("proc g(k: secret Small) -> u32\n    return k as u32\nend\n"), "expected u32, found secret u32");
    fails(&with_named("proc g(k: secret Small) -> Blob\n    return k as Blob\nend\n"), "expected Blob, found secret Blob");
    let c = ok(&with_named("static keep: Blob\nproc g(k: secret Blob)\n    var b: Blob = k\n    keep <- k\nend\n"));
    assert_eq!(c.secret_stores, 2);
    fails(&with_named("proc g(k: secret Blob)\n    var x: u64 = k\nend\n"), "expected u64, found secret Blob");
    let c = ok(&with_named("proc take(p: @Blob)\nend\nstatic keys: [secret Blob; 2]\nproc g()\n    take(&keys[0])\nend\n"));
    assert_eq!(c.secret_escapes, 1);
    fails(
        &with_named("proc take(p: @u64)\nend\nstatic keys: [secret Blob; 2]\nproc g()\n    take(&keys[0])\nend\n"),
        "expected @u64, found secret@Blob",
    );
}

#[test]
fn is_binds_the_payload_in_if_and_elif() {
    let c = ok(&with_shape(
        "proc g(p: @Shape) -> u64\n    if shape is Circle(r) then\n        return r + 1\n    elif p is Rect(q) then\n        return q.a\n    elif holder.s is Circle(r) then\n        return r\n    elif shapes[1] is Empty then\n    else\n    end\n    if (&shape) is Rect(r) then\n        return r.b\n    end\n    r = 5\n    if shape is Circle(r) then\n        y = r + 1\n    end\n    return r\nend\n",
    ));
    assert_eq!(c.is_slots.len(), 5);
    let g = c.procs.iter().find(|p| p.name == "g").unwrap();
    let bound: Vec<(&str, bool)> = c.is_slots.values().map(|s| (g.locals[*s].name.as_str(), g.locals[*s].mutable)).collect();
    assert!(bound.iter().all(|(_, m)| !m) && bound.iter().filter(|(n, _)| *n == "r").count() == 4);
    assert!(g.locals.iter().any(|l| l.name == "q" && matches!(&l.ty, super::types::Type::Ptr(..))));
    let is = |stmt: &str| with_shape(&format!("proc h(b: bool)\nend\nproc g(x: u64) -> u64\n    {}\n    return 0\nend\n", stmt));
    let misplaced = "a binding on is is only allowed as the condition of if or elif";
    for stmt in [
        "while shape is Circle(r) do end",
        "if shape is Circle(r) and x == 1 then end",
        "if x == 1 or shape is Circle(r) then end",
        "if not (shape is Circle(r)) then end",
        "y = shape is Circle(r)",
        "var y: bool = shape is Circle(r)",
        "h(shape is Circle(r))",
        "return (shape is Circle(r)) as u64",
        "match shape is Circle(r)\n    case Empty then\n    end",
    ] {
        fails(&is(stmt), &format!("test.tmxl:24: {}", misplaced));
    }
    fails(&is("if x == 1 then\n    elif x == 2 and (shape\n        is Rect(p)) then\n    end"), &format!("test.tmxl:26: {}", misplaced));
    fails(&with_shape("static b: bool = shape is Empty(e)\n"), misplaced);
    fails(&is("if shape is Empty(e) then end"), "test.tmxl:24: case 'Empty' has no payload to bind");
    fails(&is("if x == 0 then\n    elif shape is Empty(e) then\n    end"), "test.tmxl:25: case 'Empty' has no payload to bind");
    fails(&is("if shape is Square(s) then end"), "test.tmxl:24: union 'Shape' has no case 'Square'");
    fails(&is("if x is Circle(r) then end"), "is needs a union or a pointer to one, found u64");
    fails(&is("if Shape.Empty is Empty(e) then end"), "a union value can only be assigned to a place of its type");
    fails(&is("if shape is Circle(r) then\n        r <- 1\n    end"), "'r' was bound with '=' and cannot change; declare it with var");
    fails(&is("if shape is Circle(r) then\n    end\n    y = r"), "unknown name 'r'");
    fails(&is("if shape is Circle(r) then\n    elif r == 1 then\n    end"), "unknown name 'r'");
    fails(&is("if shape is Circle(r) then\n    else\n        y = r\n    end"), "unknown name 'r'");
    fails(&is("if shape is Circle(r) then\n        if r then end\n    end"), "condition must be bool, found u64");
    fails(&is("if shape is Rect(p) then\n        y = p.c\n    end"), "record 'Pair' has no field 'c'");
}

#[test]
fn multi_case_arms_count_every_case() {
    let m = |arms: &str| with_shape(&format!("proc g() -> u64\n    match shape\n{}    end\n    return 0\nend\n", arms));
    let c = ok(&m("    case Circle, Rect then\n        return 1\n    case Empty then\n"));
    assert_eq!((c.match_slots.len(), c.arm_slots.len()), (1, 0));
    ok(&m("    case Empty, Circle, Rect then\n"));
    ok(&m("    case Rect, Empty then\n    else\n        return 2\n"));
    let c = ok(&m("    case Circle(r) then\n        return r\n    case Rect, Empty then\n"));
    assert_eq!(c.arm_slots.len(), 1);
    fails(&m("    case Circle, Square then\n"), "test.tmxl:23: union 'Shape' has no case 'Square'");
    fails(&m("    case Circle, Rect then\n    case Rect then\n"), "test.tmxl:24: case 'Rect' is matched twice");
    fails(&m("    case Circle, Circle then\n"), "test.tmxl:23: case 'Circle' is matched twice");
    fails(&m("    case Rect then\n    case Empty, Rect then\n"), "test.tmxl:24: case 'Rect' is matched twice");
    fails(&m("    case Circle, Rect then\n"), "test.tmxl:22: match does not cover case 'Empty'");
    fails(&m("    case Circle, Rect, Empty then\n    else\n"), "test.tmxl:22: else is unreachable: every case is covered");
    fails(&m("    case Circle, Rect(r) then\n"), "test.tmxl:23: a binding needs a single case");
}

#[test]
fn sys_call_takes_a_number_a_pointer_and_two_words() {
    let c = ok(&format!(
        "record Req\n    a : u64\n    b : u64\nend\nproc f(p: @u8, n: u64) -> u64\n    var r: Req\n    var buf: [u8; 4]\n    sys.call(1, p, n, 0)\n    sys.call(2, &r, 0, 0)\n    return sys.call(3, &buf[0], 4, n)\nend\n{}",
        KMAIN
    ));
    let intr = c.intrinsics.values().next().unwrap();
    assert_eq!((intr.ns, intr.name, intr.params.len(), intr.ret.clone()), ("sys", "call", 4, Type::u64()));
    assert_eq!(c.intrinsics.len(), 3);
    fails(&format!("proc f(p: @u8)\n    sys.call(1, p, 2)\nend\n{}", KMAIN), "test.tmxl:2: sys.call takes 4 arguments, 3 given");
    fails(&format!("proc f(n: u64)\n    sys.call(1, n, 0, 0)\nend\n{}", KMAIN), "test.tmxl:2: expected a pointer into memory, found u64");
    fails(&format!("proc f(p: mmio@u8)\n    sys.call(1, p, 0, 0)\nend\n{}", KMAIN), "test.tmxl:2: expected a pointer into memory, found mmio@u8");
    fails(&format!("proc f(p: @u8)\n    sys.call(p, p, 0, 0)\nend\n{}", KMAIN), "test.tmxl:2: expected u64, found @u8");
    restricted_ok(&format!("proc f(p: @u8) -> u64\n    return sys.call(7, p, 1, 2)\nend\n{}", KMAIN));
}

#[test]
fn sys_write_takes_bytes_and_a_count() {
    let c = ok(&format!("proc f(p: @u8, n: u64) -> u64\n    return sys.write(p, n)\nend\n{}", KMAIN));
    let intr = c.intrinsics.values().next().unwrap();
    assert_eq!((intr.ns, intr.name, intr.params.len(), intr.ret.clone()), ("sys", "write", 2, Type::u64()));
    let c = ok(&format!(
        "proc f() -> u64\n    var buf: [u8; 4]\n    s = \"hi\"\n    sys.write(&s.bytes[0], s.len)\n    return sys.write(&buf[0], 4)\nend\n{}",
        KMAIN
    ));
    assert_eq!((c.intrinsics.len(), c.frame_escapes), (2, 1));
    fails(&format!("proc f(p: @u8)\n    sys.write(p)\nend\n{}", KMAIN), "test.tmxl:2: sys.write takes 2 arguments, 1 given");
    fails(&format!("proc f(n: u64)\n    sys.write(n, n)\nend\n{}", KMAIN), "test.tmxl:2: expected @u8, found u64");
    fails(&format!("proc f(p: mmio@u8)\n    sys.write(p, 1)\nend\n{}", KMAIN), "test.tmxl:2: expected @u8, found mmio@u8");
    fails(&format!("proc f(p: @u8) -> u32\n    return sys.write(p, 1)\nend\n{}", KMAIN), "test.tmxl:2: expected u32, found u64");
    fails(&format!("proc f(p: @u8)\n    sys.read(p, 1)\nend\n{}", KMAIN), "test.tmxl:2: unknown intrinsic sys.read");
}

#[test]
fn sys_services_is_a_reserved_builtin() {
    let c = ok(KMAIN);
    let n = c.statics.len();
    let names: Vec<&str> = c.statics[n - 7..].iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["kernel_end", "sys_services", "sys_low", "sys_high", "sys_trap", "sys_call", "sys_index"]);
    for s in &c.statics[n - 6..] {
        assert!(matches!(s.init, super::sema::StaticInit::Zero));
        assert_eq!((&s.ty, s.size), (&Type::u64(), 8));
    }
    for name in ["sys_services", "sys_low", "sys_high", "sys_trap", "sys_call"] {
        let clash = format!("test.tmxl:1: '{}' is already defined at <builtin>:0", name);
        fails(&format!("static {}: u64\n{}", name, KMAIN), &clash);
        fails(&format!("proc {}()\nend\n{}", name, KMAIN), &clash);
        ok(&format!("proc f() -> u64\n    {0} <- {0} + 1\n    return {0}\nend\n{1}", name, KMAIN));
    }
}

#[test]
fn constant_indices_into_arrays_are_bounded() {
    let both = |src: &str, error: &str| {
        assert_eq!(check_mode(src, false).err().as_deref(), Some(error));
        assert_eq!(check_mode(src, true).err().as_deref(), Some(error));
    };
    both("static a: [u8; 4]\nproc f() -> u8\n    return a[4]\nend\n", "test.tmxl:3: index 4 is out of range for [u8; 4]");
    both(
        "proc f()\n    var b: [u32; 2]\n    b[\n        2] <- 1\nend\n",
        "test.tmxl:4: index 2 is out of range for [u32; 2]",
    );
    both(
        "record R\n    v: [u16; 3]\nend\nstatic r: R\nproc f(p: @R) -> u16\n    return p.v[0] + r.v[3]\nend\n",
        "test.tmxl:6: index 3 is out of range for [u16; 3]",
    );
    both("static m: [[u8; 2]; 3]\nproc f() -> u8\n    return m[2][2]\nend\n", "test.tmxl:3: index 2 is out of range for [u8; 2]");
    both("static m: [[u8; 2]; 3]\nproc f() -> @u8\n    return &m[3][0]\nend\n", "test.tmxl:3: index 3 is out of range for [[u8; 2]; 3]");
    both(
        "const K: u64 = 4\nstatic a: [u64; 4]\nproc f() -> u64\n    return a[K - 1] + a[K]\nend\n",
        "test.tmxl:4: index 4 is out of range for [u64; 4]",
    );
    both(
        "static a: [u8; 4]\nproc f() -> u8\n    return a[0x10000000000]\nend\n",
        "test.tmxl:3: index 1099511627776 is out of range for [u8; 4]",
    );
    // Variable indices, pointer indexing and the zero-length bytes of a str are not bounded by the checker.
    ok(&format!(
        "static a: [u8; 4]\nproc f(i: u64, p: @u8, s: str) -> u8\n    a[3] <- p[100]\n    return a[i] + s.bytes[7] + a[1 + 2]\nend\n{}",
        KMAIN
    ));
    restricted_ok("static a: [u8; 4]\nproc f(i: u64, p: @u8) -> u8\n    a[3] <- p[100]\n    return a[i]\nend\n");
}

#[test]
fn a_name_sys_hides_the_namespace() {
    fails(&format!("proc f(p: @u8)\n    var sys: u64 = 0\n    sys.write(p, 1)\nend\n{}", KMAIN), "test.tmxl:3: u64 has no fields");
    fails(&format!("proc f(sys: u64, p: @u8)\n    sys.write(p, 1)\nend\n{}", KMAIN), "test.tmxl:2: u64 has no fields");
    fails(&format!("static sys: u64\nproc f(p: @u8)\n    sys.write(p, 1)\nend\n{}", KMAIN), "test.tmxl:3: u64 has no fields");
    let c = ok(&format!(
        "record Services\n    write: proc(@u8, u64) -> u64\nend\nproc keep(p: @u8, n: u64) -> u64\n    return n\nend\nproc f(p: @u8) -> u64\n    var sys: Services\n    sys.write <- keep\n    return sys.write(p, 3)\nend\n{}",
        KMAIN
    ));
    assert!(c.intrinsics.is_empty());
}

fn check_mode(src: &str, restricted: bool) -> Result<Checked, String> {
    let mut id = 0;
    let prog = parse_source(src, "test.tmxl", &mut id)?;
    check_with(&prog, Path::new("."), false, restricted)
}

/// The program checks without the flag and fails with exactly `error` in restricted mode.
fn restricted_fails(src: &str, error: &str) {
    if let Err(e) = check_mode(src, false) {
        panic!("the unrestricted check failed: {}", e);
    }
    match check_mode(src, true) {
        Ok(_) => panic!("expected the restricted error {:?}", error),
        Err(e) => assert_eq!(e, error),
    }
}

/// Without the flag the program fails with `plain`; with it the restriction is reported instead.
fn restriction_first(src: &str, plain: &str, restricted: &str) {
    assert_eq!(check_mode(src, false).err().as_deref(), Some(plain));
    assert_eq!(check_mode(src, true).err().as_deref(), Some(restricted));
}

fn restricted_ok(src: &str) -> Checked {
    check_mode(src, true).unwrap_or_else(|e| panic!("{}", e))
}

/// The program checks for x86-64 and fails with exactly `error` for aarch64 (ADR 0119).
fn x86_only_fails(src: &str, error: &str) {
    let mut id = 0;
    let prog = parse_source(src, "test.tmxl", &mut id).unwrap();
    if let Err(e) = check_for(&prog, Path::new("."), false, false, Target::X86_64) {
        panic!("the x86-64 check failed: {}", e);
    }
    assert_eq!(check_for(&prog, Path::new("."), false, false, Target::Aarch64).err().as_deref(), Some(error));
}

#[test]
fn aarch64_refuses_what_only_x86_64_has() {
    let e = |line: u32, what: &str| format!("test.tmxl:{}: {} x86-64 only; this build targets aarch64", line, what);
    x86_only_fails("static com: port@u8 = 0x3F8\n", &e(1, "port@ is"));
    x86_only_fails("proc f(q: port@u16)\nend\n", &e(1, "port@ is"));
    x86_only_fails("proc f(g: guest@u64) -> u64\n    return 0\nend\n", &e(1, "guest@ is"));
    x86_only_fails("record F\n    a: u64\nend\nhandler h at 32 (f: @F)\n    f.a <- 1\nend\n", &e(4, "handlers are"));
    x86_only_fails("proc f() -> u64\n    return cpu.rdmsr(0x10)\nend\n", &e(2, "cpu.rdmsr is"));
    x86_only_fails("proc f()\n    cpu.set_cr3(0x1000)\nend\n", &e(2, "cpu.set_cr3 is"));
    x86_only_fails("proc f() -> u64\n    return cpu.rdtsc()\nend\n", &e(2, "cpu.rdtsc is"));
    let mut id = 0;
    let portable = "static buf: [u8; 8]\nproc f(fb: mmio@u32, p: phys@u8) -> u64\n    cpu.cli()\n    cpu.sti()\n    cpu.pause()\n    cpu.hlt()\n    mem.set(&buf[0], 1, 8)\n    fb[0] <- 7\n    return buf[7] as u64\nend\n";
    let prog = parse_source(portable, "test.tmxl", &mut id).unwrap();
    check_for(&prog, Path::new("."), false, false, Target::Aarch64).unwrap();
    let prog = parse_source("proc f()\n    cpu.wrmsr(0x10, 1)\nend\n", "test.tmxl", &mut id).unwrap();
    assert_eq!(check_for(&prog, Path::new("."), false, true, Target::Aarch64).err().as_deref(), Some("test.tmxl:2: cpu intrinsics are not allowed in a run program"));
    let prog = parse_source("asm proc two() -> u64\n    mov rax, 2\n    ret\nend\n", "test.tmxl", &mut id).unwrap();
    assert_eq!(check_for(&prog, Path::new("."), false, true, Target::Aarch64).err().as_deref(), Some("test.tmxl:1: asm procedures are not allowed in a run program"));
}

#[test]
fn aarch64_assembles_asm_procs() {
    let mut id = 0;
    let good = "static n: u64 = 0\nasm proc two() -> u64\n    movz x0, #2\n    ret\nend\nasm proc use_n()\n    adr x0, n\n    bl two\n.again:\n    cbnz x1, .again\n    ret\nend\n";
    let prog = parse_source(good, "test.tmxl", &mut id).unwrap();
    check_for(&prog, Path::new("."), false, false, Target::Aarch64).unwrap();
    let fails = |src: &str, msg: &str| {
        let mut id = 0;
        let prog = parse_source(src, "test.tmxl", &mut id).unwrap();
        assert_eq!(check_for(&prog, Path::new("."), false, false, Target::Aarch64).err().as_deref(), Some(msg), "{}", src);
    };
    fails("asm proc two() -> u64\n    mov rax, 2\n    ret\nend\n", "test.tmxl:1 (asm proc two):1: unknown operand 'rax'");
    fails("proc f()\nend\nasm proc g()\n    nop\n    bl missing\nend\n", "test.tmxl:3 (asm proc g):2: undefined symbol 'missing'");
    fails("asm proc g()\n    add x0, x1, #5000\nend\n", "test.tmxl:1 (asm proc g):1: add x0, x1, #0x1388: immediate out of range");
    let prog = parse_source("asm proc two() -> u64\n    mov rax, 2\n    ret\nend\n", "test.tmxl", &mut id).unwrap();
    check_for(&prog, Path::new("."), false, false, Target::X86_64).unwrap();
}

#[test]
fn aarch64_refuses_atomics_off_their_word() {
    let rec = "record R
    flag: bool
    n: u64
    m: u64
end
record S
    tag: u32
    r: R
end
static r: R
static s: S
static rs: [R; 2]
static ws: [u64; 4]
";
    let e = |line: u32, op: &str, at: u64| format!("test.tmxl:{}: atomic.{} needs an 8-byte aligned word on aarch64; this one lies at byte {} of its record", line, op, at);
    x86_only_fails(&format!("{}proc f() -> u64
    return atomic.load(&r.n)
end
", rec), &e(15, "load", 1));
    x86_only_fails(&format!("{}proc f()
    atomic.store(&s.r.m, 1)
end
", rec), &e(15, "store", 13));
    x86_only_fails(&format!("{}proc f() -> u64
    return atomic.add(&rs[1].n, 1)
end
", rec), &e(15, "add", 18));
    x86_only_fails(&format!("{}proc f(p: @R) -> bool
    return atomic.cas(&p.m, 0, 1)
end
", rec), &e(15, "cas", 9));
    let mut id = 0;
    let fine = format!("{}proc f(p: @R, i: u64) -> u64
    x = atomic.load(&ws[i])
    y = atomic.swap(&ws[2], x)
    return atomic.load(trust @u64 p) + y
end
", rec);
    let prog = parse_source(&fine, "test.tmxl", &mut id).unwrap();
    check_for(&prog, Path::new("."), false, false, Target::Aarch64).unwrap();
}

#[test]
fn restricted_mode_rejects_trust() {
    let e = |line: u32| format!("test.tmxl:{}: trust is not allowed in a run program", line);
    restricted_fails("proc f(x: u64) -> @u64\n    return trust @u64 x\nend\n", &e(2));
    restricted_fails("const A: u64 = 1\nconst B: u64 = trust u64 A\n", &e(2));
    restricted_fails(
        "static p: @u8\nproc f() -> u64\n    var n: u64 = 0\n    if p != 0 then\n        n <- trust u64 p\n    end\n    return n\nend\n",
        &e(5),
    );
    restricted_fails("proc f(x: u64)\n    p = trust port@u8 x\nend\n", &e(2));
    restriction_first("proc f(x: u64) -> bool\n    return trust bool x\nend\n", "test.tmxl:2: trust converts to pointer or integer types", &e(2));
}

#[test]
fn restricted_mode_rejects_hardware_spaces() {
    let e = |line: u32| format!("test.tmxl:{}: port@, mmio@ and phys@ are not allowed in a run program", line);
    restricted_fails("static com: port@u8 = 0x3F8\n", &e(1));
    restricted_fails("proc f()\nend\nproc g(fb: mmio@u32, i: u64)\n    fb[i] <- 0\nend\n", &e(3));
    restricted_fails("proc f() -> phys@u8\n    return 0\nend\n", &e(1));
    restricted_fails("proc f() -> u64\n    return sizeof(phys@u8)\nend\n", &e(2));
    restricted_fails("proc f()\n    var q: @port@u8\nend\n", &e(2));
    restricted_fails("static h: proc(mmio@u32)\n", &e(1));
    restricted_fails("const P: phys@u8 = 0x1000\n", &e(1));
    restricted_fails("record R\n    a: u8\n    p: port@u8\nend\n", &e(1));
    restricted_fails("union U\n    A\n    B: mmio@u8\nend\n", &e(1));
    restriction_first("static p: port@u16be = 0x3F8\n", "test.tmxl:1: port@ cannot hold big-endian types", &e(1));
    restriction_first("proc f()\n    var q: port@Missing\nend\n", "test.tmxl:2: unknown type 'Missing'", &e(2));
    restricted_ok("static buf: [u8; 4]\nproc f(p: @u8, k: secret@u8, q: frame@u8, g: proc(@u8) -> u8) -> u8\n    return p^ + q^ + g(&buf[0])\nend\n");
}

#[test]
fn restricted_mode_rejects_asm_procs_and_handlers() {
    let asm = |line: u32| format!("test.tmxl:{}: asm procedures are not allowed in a run program", line);
    let handler = |line: u32| format!("test.tmxl:{}: handlers are not allowed in a run program", line);
    restricted_fails("asm proc two() -> u64\n    mov rax, 2\n    ret\nend\n", &asm(1));
    restricted_fails("proc f()\nend\nasm proc out(p: port@u8)\n    ret\nend\n", &asm(3));
    restricted_fails("record F\n    a: u64\nend\nhandler h at 32 (f: @F)\n    f.a <- 1\nend\n", &handler(4));
    restriction_first(
        "record F\n    a: u64\nend\nhandler h at 300 (f: @F)\nend\n",
        "test.tmxl:4: handler vectors range from 0 to 255",
        &handler(4),
    );
}

#[test]
fn restricted_mode_allows_only_cpu_pause() {
    let e = |line: u32| format!("test.tmxl:{}: cpu intrinsics are not allowed in a run program", line);
    restricted_fails("proc f()\n    cpu.hlt()\nend\n", &e(2));
    restricted_fails("proc f() -> u64\n    var t: u64 = 0\n    t <- cpu.rdtsc()\n    return t\nend\n", &e(3));
    restricted_fails("proc f()\n    cpu.pause()\n    cpu.wrmsr(0x10, 1)\nend\n", &e(3));
    restriction_first("proc f()\n    cpu.frob()\nend\n", "test.tmxl:2: unknown intrinsic cpu.frob", &e(2));
    let c = restricted_ok(
        "static a: [u8; 8]\nstatic b: [u8; 8]\nproc f() -> u64\n    cpu.pause()\n    mem.set(&a[0], 7, 8)\n    mem.copy(&b[0], &a[0], 8)\n    var k: secret u8 = 3\n    n = sys.write(&b[0], 8)\n    return n + b[7] as u64\nend\nproc kmain(u: u64) -> u64 in boot\n    return f()\nend\n",
    );
    assert_eq!((c.intrinsics.len(), c.trust_count), (4, 0));
    assert!(c.entry.is_some());
}

#[test]
fn restricted_mode_hides_the_builtin_statics() {
    let e = |line: u32| format!("test.tmxl:{}: the built-in statics are not available in a run program", line);
    restricted_fails("proc f() -> u64\n    return kernel_end\nend\n", &e(2));
    restricted_fails("proc f() -> u64\n    var x: u64 = 0\n    x <- handler_stubs[3]\n    return x\nend\n", &e(3));
    restricted_fails("proc f()\n    sys_services <- 0x1000\nend\n", &e(2));
    restricted_fails("proc f() -> u64\n    p = &sys_services\n    return p^\nend\n", &e(2));
    restricted_fails("proc f() -> u64\n    return sys_high - sys_low\nend\n", &e(2));
    restricted_fails("proc f()\n    var x: u64 = 0\n    sys_low <- x\nend\n", &e(3));
    restricted_fails("proc f() -> @u64\n    return &sys_trap\nend\n", &e(2));
    restricted_ok("proc f() -> u64\n    var kernel_end: u64 = 4\n    return kernel_end\nend\n");
}

#[test]
fn restricted_mode_forges_no_pointer_from_a_literal() {
    let e = |line: u32| format!("test.tmxl:{}: integer literals cannot become pointers in a run program", line);
    restricted_fails("static p: @u64 = 0x100000\n", &e(1));
    restricted_fails("const A: u64 = 1\nconst P: @u8 = 0x1000\n", &e(2));
    restriction_first(
        "proc f(p: @u8) -> bool\n    return p == 0x1000\nend\n",
        "test.tmxl:2: integer literals become pointers only in static and constant initializers; use trust",
        &e(2),
    );
    restriction_first(
        "proc g(p: @u8)\nend\nproc f()\n    g(\n        0x1000)\nend\n",
        "test.tmxl:5: integer literals become pointers only in static and constant initializers; use trust",
        &e(5),
    );
    restricted_ok("static p: @u64 = 0\nconst Q: @u8 = 0\nproc f(p: @u8) -> bool\n    var q: @u8 = 0\n    return p == 0 and q == Q\nend\n");
}

#[test]
fn core_code_reaches_only_core_statics() {
    let base = "record Slot\n    go : u64\nend\nstatic slots : [Slot; 4] in core\nstatic procs : u64\n";
    ok(&format!("{}proc run(i: u64) in core\n    slots[i].go <- slots[i].go + 1\nend\nproc feed() in thread\n    slots[0].go <- procs\nend\n{}", base, KMAIN));
    fails(
        &format!("{}proc run() in core\n    procs <- 1\nend\n{}", base, KMAIN),
        "test.tmxl:7: static 'procs' is not in core and cannot be used in context core",
    );
    fails(&format!("{}proc run() in core\nend\nproc f() in thread\n    run()\nend\n{}", base, KMAIN), "test.tmxl:9: cannot call 'run' (context core) from context thread");
    fails(&format!("{}proc t() in thread\nend\nproc run() in core\n    t()\nend\n{}", base, KMAIN), "test.tmxl:9: cannot call 't' (context thread) from context core");
    fails("static x : u64 in boot\n", "only core or a domain may follow the in of a static");
    fails("arena core : [u64; 4] in work\n", "");
    fails("arena a : [u64; 4] in core\n", "'core' is a built-in context, not a lifetime");
}

#[test]
fn core_code_calls_only_core_safe_any_procedures() {
    let base = "static slots : [u64; 4] in core\nstatic procs : u64\nstatic hook : proc(u64) = sink\nproc sink(v: u64)\nend\n";
    // Line 6 on: helpers, then the core procedure whose call is checked.
    ok(&format!("{}proc add(a: u64, b: u64) -> u64\n    return a + b\nend\nproc bump(i: u64)\n    slots[i] <- add(slots[i], 1)\nend\nproc run() in core\n    bump(0)\nend\n{}", base, KMAIN));
    fails(
        &format!("{}proc touch()\n    procs <- 1\nend\nproc run() in core\n    touch()\nend\n{}", base, KMAIN),
        "test.tmxl:10: cannot call 'touch' (context any) from context core: it uses the static 'procs'",
    );
    fails(
        &format!("{}proc touch()\n    procs <- 1\nend\nproc mid()\n    touch()\nend\nproc run() in core\n    mid()\nend\n{}", base, KMAIN),
        "test.tmxl:13: cannot call 'mid' (context any) from context core: it calls 'touch', which is not core-safe",
    );
    fails(
        &format!("{}proc via(p: proc(u64))\n    p(1)\nend\nproc run() in core\n    via(sink)\nend\n{}", base, KMAIN),
        "cannot call 'via' (context any) from context core: it calls through a procedure value",
    );
    fails(
        &format!("{}proc say(p: @u8)\n    sys.write(p, 1)\nend\nproc run() in core\n    var b: [u8; 1]\n    say(&b[0])\nend\n{}", base, KMAIN),
        "cannot call 'say' (context any) from context core: it uses sys.write",
    );
    fails(&format!("{}proc run(p: proc(u64)) in core\n    p(1)\nend\n{}", base, KMAIN), "test.tmxl:7: a call through a procedure value in context core needs a procedure type in core");
    ok(&format!("{}proc tick(v: u64) in core\n    slots[0] <- v\nend\nstatic core_hook : proc(u64) in core in core = tick\nproc run() in core\n    core_hook(2)\nend\n{}", base, KMAIN));
    fails(&format!("{}proc run() in core\n    sys.write(0, 0)\nend\n{}", base, KMAIN), "test.tmxl:7: sys.write cannot be used in context core");
    // Recursion between unsafe procedures ends; recursion between safe ones stays safe.
    ok(&format!("{}proc even(n: u64) -> bool\n    if n == 0 then return true end\n    return odd(n - 1)\nend\nproc odd(n: u64) -> bool\n    if n == 0 then return false end\n    return even(n - 1)\nend\nproc run() in core\n    even(4)\nend\n{}", base, KMAIN));
}

#[test]
fn core_asm_procedures_and_the_restricted_mode() {
    let base = "static slots : [u64; 4] in core\nstatic plain : u64\n";
    ok(&format!("{}asm proc enter(c: u64) in core\n    ret\nend\nproc run() in core\n    enter(1)\nend\n{}", base, KMAIN));
    fails(
        &format!("{}asm proc raw()\n    lea rax, [rip + plain]\n    ret\nend\nproc run() in core\n    raw()\nend\n{}", base, KMAIN),
        "test.tmxl:8: cannot call 'raw' (context any) from context core: it is an asm procedure",
    );
    fails(
        &format!("{}asm proc raw()\n    call run\n    ret\nend\nproc run() in core\n    raw()\nend\n{}", base, KMAIN),
        "test.tmxl:8: cannot call 'raw' (context any) from context core: it is an asm procedure",
    );
    // A body that names no static and no procedure is as safe as an intrinsic (ADR 0135).
    ok(&format!("{}asm proc bare() -> u64\n    mov rax, 1\n    ret\nend\nproc run() in core\n    bare()\nend\n{}", base, KMAIN));
    restricted_fails("static s : u64 in core\n", "test.tmxl:1: core is not allowed in a run program");
    restricted_fails("proc f() in core\nend\n", "test.tmxl:1: core is not allowed in a run program");
}
