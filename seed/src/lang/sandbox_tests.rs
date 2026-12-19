//! Sandbox mode (ADR 0017): the exact check sequences, the trap block and restricted programs that stay in bounds.

use super::codegen::Output;
use super::host_tests::{generate_mode, run_program};
use crate::host;

/// One piece of an expected byte sequence.
enum P<'a> {
    B(&'a [u8]),
    /// An instruction ending in a rip-relative displacement to a symbol.
    Rip(&'a [u8], &'a str),
    /// The address check for an access of the given width.
    Check(u8),
    /// The range check of `[rax, rax + rdx)` of `mem.copy` and `mem.set`.
    Range,
    /// `lea rcx, [rip + sys_trap]; call [rcx]`, the block the checks jump to.
    Trap,
}
use P::*;

fn symbol(out: &Output, name: &str) -> usize {
    out.symbols.iter().find(|(n, _)| n == name).map(|(_, v)| *v as usize).unwrap_or_else(|| panic!("no symbol {}", name))
}

/// The start and end of a procedure; procedures follow each other in declaration order.
fn proc_span(out: &Output, name: &str, next: &str) -> (usize, usize) {
    (symbol(out, name), symbol(out, next))
}

/// The bytes the pieces stand for at `at`, with the checks jumping to `trap`.
fn expected(out: &Output, at: usize, trap: usize, pieces: &[P]) -> Vec<u8> {
    let mut v: Vec<u8> = Vec::new();
    let rel = |v: &mut Vec<u8>, target: usize| {
        let end = at + v.len() + 4;
        v.extend_from_slice(&((target as i64 - end as i64) as i32).to_le_bytes());
    };
    let jcc = |v: &mut Vec<u8>, cc: u8| {
        v.extend_from_slice(&[0x0F, cc]);
        rel(v, trap);
    };
    let lea_rcx = |v: &mut Vec<u8>, name: &str| {
        v.extend_from_slice(&[0x48, 0x8D, 0x0D]);
        rel(v, symbol(out, name));
    };
    for p in pieces {
        match p {
            B(b) => v.extend_from_slice(b),
            Rip(prefix, name) => {
                v.extend_from_slice(prefix);
                rel(&mut v, symbol(out, name));
            }
            Check(_) | Range => {
                lea_rcx(&mut v, "sys_low");
                v.extend_from_slice(&[0x48, 0x3B, 0x01]);
                jcc(&mut v, 0x82);
                lea_rcx(&mut v, "sys_high");
                v.extend_from_slice(&[0x48, 0x8B, 0x09]);
                match p {
                    Check(w) => v.extend_from_slice(&[0x48, 0x83, 0xE9, *w]),
                    _ => {
                        v.extend_from_slice(&[0x48, 0x29, 0xD1]);
                        jcc(&mut v, 0x82);
                    }
                }
                v.extend_from_slice(&[0x48, 0x39, 0xC8]);
                jcc(&mut v, 0x87);
            }
            Trap => {
                lea_rcx(&mut v, "sys_trap");
                v.extend_from_slice(&[0xFF, 0x11]);
            }
        }
    }
    v
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02X}", x)).collect::<Vec<_>>().join(" ")
}

/// The procedure `name` (followed by `next`) consists of exactly the pieces; its trap block is its last 9 bytes.
fn expect_proc(out: &Output, name: &str, next: &str, pieces: &[P]) {
    let (start, end) = proc_span(out, name, next);
    let want = expected(out, start, end - 9, pieces);
    assert_eq!(hex(&out.blob[start..end]), hex(&want), "procedure {}", name);
}

/// The procedure `name` ends with the pieces.
fn expect_end(out: &Output, name: &str, next: &str, pieces: &[P]) {
    let (_, end) = proc_span(out, name, next);
    let at = end - expected(out, 0, 0, pieces).len();
    let want = expected(out, at, end - 9, pieces);
    assert_eq!(hex(&out.blob[at..end]), hex(&want), "end of procedure {}", name);
}

/// The pieces occur somewhere in the procedure `name`.
fn expect_in(out: &Output, name: &str, next: &str, pieces: &[P]) {
    let (start, end) = proc_span(out, name, next);
    let found = (start..end).any(|at| {
        let want = expected(out, at, end - 9, pieces);
        at + want.len() <= end && out.blob[at..at + want.len()] == want[..]
    });
    assert!(found, "procedure {} lacks {}", name, hex(&expected(out, start, end - 9, pieces)));
}

/// Whether any `lea rcx, [rip + d]` in `[start, end)` refers to one of the three sandbox statics.
fn refers_to_sandbox_statics(out: &Output, start: usize, end: usize) -> bool {
    let slots = ["sys_low", "sys_high", "sys_trap"].map(|n| symbol(out, n));
    (start..end.saturating_sub(7)).any(|at| {
        out.blob[at..at + 3] == [0x48, 0x8D, 0x0D] && {
            let disp = i32::from_le_bytes(out.blob[at + 3..at + 7].try_into().unwrap()) as i64;
            slots.contains(&((at as i64 + 7 + disp) as usize))
        }
    })
}

const FORMS: &str = "union U
    A: u64
    B
end
union F
    X
    Y
end
record R
    u: U
    f: F
    n: u16
end
static r: R
static buf: [u8; 256]
static src: [u8; 16]
static counter: u64
proc load(p: @u32) -> u32
    return p^
end
proc store(i: u8)
    buf[i] <- 7
    r.n <- 9
end
proc lit(q: @U, v: u64)
    q^ <- U.A(v)
    r.f <- F.Y
end
proc subject(q: @U) -> u64
    var n: u64 = 0
    match q
    case A(x) then n <- x
    case B then n <- 1
    end
    match r.u
    case A(x) then n <- n + x
    case B then n <- n + 2
    end
    if q is A(y) then n <- n + y end
    return n
end
proc test_is(q: @U) -> bool
    return q is B
end
proc copy_n(n: u64)
    mem.copy(&buf[0], &src[0], n)
end
proc set_n(n: u64)
    mem.set(&buf[0], 0, n)
end
proc plain(a: u64) -> u64
    var u: U
    u <- U.B
    match u
    case A(x) then counter <- counter + x
    case B then counter <- counter + 1
    end
    p = &buf[3]
    return a + counter
end
proc kmain(z: u64) -> u64 in boot
    return plain(z)
end
";

const PROLOGUE: &[u8] = &[0x55, 0x48, 0x89, 0xE5];
const EPILOGUE: &[u8] = &[0x48, 0x89, 0xEC, 0x5D, 0xC3];
const RETURN: &[u8] = &[0xE9, 0, 0, 0, 0];
const LEA_RAX: &[u8] = &[0x48, 0x8D, 0x05];

#[test]
fn loads_and_stores_through_places_are_checked() {
    let out = generate_mode(FORMS, true);
    expect_proc(
        &out,
        "load",
        "store",
        &[B(PROLOGUE), B(&[0x48, 0x8B, 0x45, 0x10]), Check(4), B(&[0x8B, 0x00]), B(RETURN), B(EPILOGUE), Trap],
    );
    expect_proc(
        &out,
        "store",
        "lit",
        &[
            B(PROLOGUE),
            Rip(LEA_RAX, "buf"),
            B(&[0x50, 0x48, 0x8B, 0x45, 0x10, 0x59, 0x48, 0x01, 0xC8]),
            Check(1),
            B(&[0x50, 0x48, 0xC7, 0xC0, 7, 0, 0, 0, 0x59, 0x88, 0x01]),
            Rip(LEA_RAX, "r"),
            B(&[0x48, 0x83, 0xC0, 24]),
            Check(2),
            B(&[0x50, 0x48, 0xC7, 0xC0, 9, 0, 0, 0, 0x59, 0x66, 0x89, 0x01]),
            B(EPILOGUE),
            Trap,
        ],
    );
}

#[test]
fn union_literals_and_subjects_are_checked_with_the_union_size() {
    let out = generate_mode(FORMS, true);
    expect_proc(
        &out,
        "lit",
        "subject",
        &[
            B(PROLOGUE),
            B(&[0x48, 0x8B, 0x45, 0x18]),
            Check(16),
            B(&[0x50, 0x48, 0x8B, 0x45, 0x10, 0x59, 0x48, 0x89, 0x41, 0x08, 0x48, 0xC7, 0x01, 0, 0, 0, 0]),
            Rip(LEA_RAX, "r"),
            B(&[0x48, 0x83, 0xC0, 16]),
            Check(8),
            B(&[0x50, 0x59, 0x48, 0xC7, 0x01, 1, 0, 0, 0]),
            B(EPILOGUE),
            Trap,
        ],
    );
    expect_in(&out, "subject", "test_is", &[B(&[0x48, 0x8B, 0x45, 0x10]), Check(16), B(&[0x48, 0x89, 0x45])]);
    expect_in(&out, "subject", "test_is", &[Rip(LEA_RAX, "r"), Check(16), B(&[0x48, 0x89, 0x45])]);
    expect_in(
        &out,
        "subject",
        "test_is",
        &[B(&[0x48, 0x8B, 0x45, 0x10]), Check(16), B(&[0x48, 0x81, 0x38, 0, 0, 0, 0, 0x0F, 0x85])],
    );
    expect_end(&out, "subject", "test_is", &[B(EPILOGUE), Trap]);
    expect_proc(
        &out,
        "test_is",
        "copy_n",
        &[
            B(PROLOGUE),
            B(&[0x48, 0x8B, 0x45, 0x10]),
            Check(16),
            B(&[0x48, 0x81, 0x38, 1, 0, 0, 0, 0x0F, 0x94, 0xC0, 0x0F, 0xB6, 0xC0]),
            B(RETURN),
            B(EPILOGUE),
            Trap,
        ],
    );
}

#[test]
fn mem_copy_and_set_check_their_ranges() {
    let out = generate_mode(FORMS, true);
    expect_proc(
        &out,
        "copy_n",
        "set_n",
        &[
            B(PROLOGUE),
            Rip(LEA_RAX, "buf"),
            B(&[0x50]),
            Rip(LEA_RAX, "src"),
            B(&[0x50, 0x48, 0x8B, 0x45, 0x10]),
            B(&[0x48, 0x89, 0xC2, 0x48, 0x8B, 0x04, 0x24]),
            Range,
            B(&[0x48, 0x8B, 0x44, 0x24, 0x08]),
            Range,
            B(&[0x48, 0x89, 0xD0, 0x48, 0x89, 0xC1, 0x5E, 0x5F, 0xF3, 0xA4]),
            B(EPILOGUE),
            Trap,
        ],
    );
    expect_proc(
        &out,
        "set_n",
        "plain",
        &[
            B(PROLOGUE),
            Rip(LEA_RAX, "buf"),
            B(&[0x50, 0x31, 0xC0, 0x50, 0x48, 0x8B, 0x45, 0x10]),
            B(&[0x48, 0x89, 0xC2, 0x48, 0x8B, 0x44, 0x24, 0x08]),
            Range,
            B(&[0x48, 0x89, 0xD0, 0x48, 0x89, 0xC1, 0x58, 0x5F, 0xF3, 0xAA]),
            B(EPILOGUE),
            Trap,
        ],
    );
}

#[test]
fn names_and_addresses_need_no_check_and_no_trap_block() {
    let out = generate_mode(FORMS, true);
    let (start, end) = proc_span(&out, "plain", "kmain");
    assert_eq!(out.blob[end - EPILOGUE.len()..end], *EPILOGUE, "plain ends with its epilogue");
    assert!(!refers_to_sandbox_statics(&out, start, end), "plain has no check");
    for (name, next) in [("load", "store"), ("store", "lit"), ("lit", "subject"), ("subject", "test_is")] {
        let (start, end) = proc_span(&out, name, next);
        let traps = (start..end - 1).filter(|&at| out.blob[at..at + 2] == [0xFF, 0x11]).count();
        assert_eq!(traps, 1, "one trap block in {}", name);
    }
}

#[test]
fn without_the_flag_the_code_is_unchanged() {
    let out = generate_mode(FORMS, false);
    let (start, end) = proc_span(&out, "load", "store");
    assert_eq!(
        hex(&out.blob[start..end]),
        hex(&[PROLOGUE, &[0x48, 0x8B, 0x45, 0x10, 0x8B, 0x00], RETURN, EPILOGUE].concat())
    );
    assert!(!refers_to_sandbox_statics(&out, 0, out.text_size));
    let sandboxed = generate_mode(FORMS, true);
    assert!(sandboxed.text_size > out.text_size);
    assert_eq!(sandboxed.bss_size, out.bss_size);
}

const IN_BOUNDS: &str = "union Shape
    Circle: u64
    Square: u64
    Empty
end
record Slot
    shape: Shape
    tag: u16
end
static slots: [Slot; 3]
static data: [u8; 32]
static saved: [u8; 32]
static total: u64

proc area(s: @Shape) -> u64
    var a: u64 = 0
    match s
    case Circle(r) then a <- 3 * r * r
    case Square(w) then a <- w * w
    case Empty then a <- 0
    end
    return a
end

proc kmain(u: u64) -> u64 in boot
    for i in 0 .. 32 do data[i] <- i as u8 end
    mem.copy(&saved[0], &data[0], 32)
    mem.set(&data[0], 0, 16)
    slots[0].shape <- Shape.Circle(2)
    slots[1].shape <- Shape.Square(5)
    slots[2].shape <- Shape.Empty
    var digits: [u8; 8]
    var sum: u64 = 0
    for i in 0 .. 3 do
        slots[i].tag <- i as u16 + 1
        sum <- sum + area(&slots[i].shape) * slots[i].tag as u64
        digits[i] <- saved[i + 29]
    end
    match slots[1].shape
    case Square(w) then sum <- sum + w
    case Circle, Empty then sum <- sum + 1000
    end
    if slots[0].shape is Circle(r) then sum <- sum + r end
    total <- sum + data[15] as u64 + data[16] as u64 + digits[0] as u64 + digits[2] as u64
    return total
end
";

#[test]
fn restricted_programs_that_stay_in_bounds_run_on_the_host() {
    assert_eq!(run_program(IN_BOUNDS), 145);
    let out = generate_mode(IN_BOUNDS, true);
    assert!(refers_to_sandbox_statics(&out, 0, out.text_size), "the restricted program is checked");
    assert_eq!(host::run(&out).unwrap_or_else(|e| panic!("{}", e)), 145);
}

#[test]
fn the_host_fills_the_sandbox_slots() {
    let src = "proc kmain(u: u64) -> u64 in boot
    var local: u64 = 0
    lo = sys_low
    hi = sys_high
    if lo == 0 or hi <= lo then return 1 end
    if trust u64 &sys_low < lo or trust u64 &sys_low >= hi then return 2 end
    if trust u64 &local < lo or trust u64 &local >= hi then return 3 end
    t = trust @u8 sys_trap
    if t[0] != 0x0F or t[1] != 0x0B then return 4 end
    if trust u64 t != sys_services + 3 then return 5 end
    return 0
end
";
    assert_eq!(run_program(src), 0);
}

const COMPOUND: &str = "static s: u16
static buf: [u8; 8]
proc bump(q: @u32)
    q^ += 5
end
proc own()
    var x: u8 = 1
    x += 2
    s -= 1
end
proc kmain(u: u64) -> u64 in boot
    var v: u32 = 7
    bump(&v)
    for i in 0 .. 8 do
        buf[i] += i as u8
        buf[i] *= 2
    end
    s <- 10
    own()
    return v as u64 * 1000 + buf[7] as u64 * 10 + s as u64
end
";

#[test]
fn a_compound_assignment_checks_its_place_once() {
    let out = generate_mode(COMPOUND, true);
    expect_proc(
        &out,
        "bump",
        "own",
        &[
            B(PROLOGUE),
            B(&[0x48, 0x8B, 0x45, 0x10]),
            Check(4),
            B(&[0x50, 0x8B, 0x00, 0x50, 0x48, 0xC7, 0xC0, 5, 0, 0, 0, 0x48, 0x89, 0xC1, 0x58, 0x48, 0x01, 0xC8, 0x89, 0xC0, 0x59, 0x89, 0x01]),
            B(EPILOGUE),
            Trap,
        ],
    );
    let (start, end) = proc_span(&out, "own", "kmain");
    assert!(!refers_to_sandbox_statics(&out, start, end), "a local and a static by name need no check");
    assert_eq!(run_program(COMPOUND), 12 * 1000 + 140 + 9);
    assert_eq!(host::run(&out).unwrap_or_else(|e| panic!("{}", e)), 12 * 1000 + 140 + 9);
}
