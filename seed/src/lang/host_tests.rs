//! End-to-end tests: compile small programs and run the machine code in this process.

use std::path::Path;

use super::codegen::{EntryKind, Output, generate};
use super::parse_source;
use super::sema::{check, check_with};
use crate::host;

fn run(body: &str) -> u64 {
    run_program(&format!("proc kmain(unused: u64) -> u64 in boot\n{}\nend\n", body))
}

pub(super) fn run_program(src: &str) -> u64 {
    let mut id = 0;
    let prog = parse_source(src, "test.tmxl", &mut id).unwrap_or_else(|e| panic!("{}", e));
    let c = check(&prog, Path::new(".")).unwrap_or_else(|e| panic!("{}", e));
    let out = generate(&c, 0, 0, EntryKind::Host, false).unwrap_or_else(|e| panic!("{}", e));
    host::run(&out).unwrap_or_else(|e| panic!("{}", e))
}

#[test]
fn arithmetic_with_locals() {
    assert_eq!(run("var a = 7\n var b = 3\n return (a + b) * 4 - a / 2"), 37);
    assert_eq!(run("var a = 17\n var b = 5\n return a % b + (a << 2) + (a >> 1) + (a & b) + (a | b) + (a xor b)"), 2 + 68 + 8 + 1 + 21 + 20);
    assert_eq!(run("var a = 5\n return -a + 10"), 5);
    assert_eq!(run("var a: u64 = 5\n return ~a + 6"), 0);
}

#[test]
fn loops_and_control_flow() {
    assert_eq!(run("var s: u64 = 0\n for i in 1 .. 101 do s <- s + i end\n return s"), 5050);
    assert_eq!(
        run("var n: u64 = 0\n var c: u64 = 0\n while n < 20 do\n n <- n + 1\n if n % 3 == 0 then continue end\n if n > 15 then break end\n c <- c + 1\n end\n return c"),
        10
    );
    assert_eq!(run("var t: u64 = 0\n for i in 0 .. 3 do for j in 0 .. 3 do if i == j then continue end\n t <- t + 1 end end\n return t"), 6);
    assert_eq!(run("var i: u64 = 0\n loop\n i <- i + 1\n if i == 9 then break end\n end\n return i"), 9);
    assert_eq!(run("var a = 1\n if a == 0 then return 10 elif a == 1 then return 20 else return 30 end\n return 40"), 20);
}

#[test]
fn procedures_and_recursion() {
    let src = "proc fib(n: u64) -> u64\n if n < 2 then return n end\n return fib(n - 1) + fib(n - 2)\nend\nproc kmain(u: u64) -> u64 in boot\n return fib(20)\nend\n";
    assert_eq!(run_program(src), 6765);
    let src = "proc mul3(a: u64, b: u64, c: u64) -> u64\n return a * b * c\nend\nproc kmain(u: u64) -> u64 in boot\n return mul3(2, 3, 7)\nend\n";
    assert_eq!(run_program(src), 42);
}

#[test]
fn records_statics_and_pointers() {
    let src = "record P\n a: u32\n b: u8\nend\nstatic p: P\nproc kmain(u: u64) -> u64 in boot\n p.a <- 1000\n p.b <- 200\n q = &p\n q.a <- q.a + 1\n return q.a as u64 + p.b as u64\nend\n";
    assert_eq!(run_program(src), 1201);
    let src = "static counter: u64 = 5\nproc bump()\n counter <- counter + 1\nend\nproc kmain(u: u64) -> u64 in boot\n bump()\n bump()\n r = &counter\n r^ <- r^ * 2\n return counter\nend\n";
    assert_eq!(run_program(src), 14);
    let src = "record R\n v: [u64; 3]\nend\nstatic rs: [R; 2]\nproc kmain(u: u64) -> u64 in boot\n rs[1].v[2] <- 9\n rs[0].v[0] <- 1\n var i = 1\n return rs[i].v[2] * 10 + rs[0].v[0]\nend\n";
    assert_eq!(run_program(src), 91);
}

#[test]
fn narrow_and_signed_integers() {
    assert_eq!(run("var x: u8 = 250\n x <- x + 10\n return x as u64"), 4);
    assert_eq!(run("var a: i64 = -7\n var b: i64 = 2\n return (a / b) as u64"), (-3i64) as u64);
    assert_eq!(run("var a: i64 = -7\n var b: i64 = 2\n return (a % b) as u64"), (-1i64) as u64);
    assert_eq!(run("var c: i32 = -5\n return (c < 0) as u64 + ((c >> 1) == -3) as u64"), 2);
    assert_eq!(run("var v: u64 = 0x1234\n return ((v >> 8) as u8) as u64 * 256 + (v as u8) as u64"), 0x1234);
    assert_eq!(run("var a: u16 = 65535\n a <- a + 1\n return a as u64"), 0);
    assert_eq!(run("var a: u8 = 200\n var b: u8 = 100\n return (a < b) as u64 * 10 + (a > b) as u64"), 1);
}

#[test]
fn strings_and_local_arrays() {
    assert_eq!(run("s = \"hello\"\n return s.len + s.bytes[1] as u64"), 5 + 101);
    assert_eq!(run("var a: [u64; 4]\n a[0] <- 1\n a[1] <- 2\n a[2] <- a[0] + a[1]\n return a[2] * 10 + a[3]"), 30);
    assert_eq!(run("var b: [u8; 4]\n var i = 2\n b[i] <- 7\n p = &b[0]\n return p[2] as u64 + b[1] as u64"), 7);
}

#[test]
fn asm_procs_and_proc_pointers() {
    let src = "asm proc add2(a: u64, b: u64) -> u64\n    mov rax, [rsp + 16]\n    add rax, [rsp + 8]\n    ret\nend\nproc kmain(u: u64) -> u64 in boot\n return add2(40, 2)\nend\n";
    assert_eq!(run_program(src), 42);
    let src = "proc inc(x: u64) -> u64\n return x + 1\nend\nstatic f: proc(u64) -> u64 = inc\nproc kmain(u: u64) -> u64 in boot\n g = inc\n var h: proc(u64) -> u64 = g\n return f(1) + g(2) + h(3)\nend\n";
    assert_eq!(run_program(src), 2 + 3 + 4);
    let src = "static n: u64 = 7\nasm proc read_n() -> u64\n    mov rax, [rip + n]\n    ret\nend\nproc kmain(u: u64) -> u64 in boot\n return read_n() * 2\nend\n";
    assert_eq!(run_program(src), 14);
}

#[test]
fn logic_short_circuits() {
    let src = "static n: u64\nproc bump() -> bool\n n <- n + 1\n return true\nend\nproc kmain(u: u64) -> u64 in boot\n var f = false\n var t = true\n if f and bump() then end\n if t or bump() then end\n if t and bump() then end\n if f or bump() then end\n return n * 10 + (not f) as u64\nend\n";
    assert_eq!(run_program(src), 21);
}

#[test]
fn memory_intrinsics() {
    let src = "static a: [u8; 8]\nstatic b: [u8; 8]\nproc kmain(u: u64) -> u64 in boot\n mem.set(&a[0], 7, 8)\n mem.copy(&b[0], &a[0], 8)\n return b[7] as u64 + b[0] as u64\nend\n";
    assert_eq!(run_program(src), 14);
}

#[test]
fn static_initializers_are_visible() {
    let src = "static t: [u16; 4] = [1, 2, 3]\nstatic s: str = \"abc\"\nstatic w: u32 = 0xDEADBEEF\nproc kmain(u: u64) -> u64 in boot\n return t[0] as u64 + t[2] as u64 + t[3] as u64 + s.len + s.bytes[2] as u64 + (w == 0xDEADBEEF) as u64\nend\n";
    assert_eq!(run_program(src), 1 + 3 + 0 + 3 + 99 + 1);
}

#[test]
fn handlers_fill_the_stub_table() {
    let src = "record F\n a: u64\nend\nhandler h at 32 (f: @F)\n f.a <- 1\nend\nhandler pf at 14 (f: @F)\nend\nproc kmain(u: u64) -> u64 in boot\n return (handler_stubs[32] != 0) as u64 + (handler_stubs[14] != handler_stubs[32]) as u64 + (handler_stubs[33] == 0) as u64 + (kernel_end != 0) as u64\nend\n";
    assert_eq!(run_program(src), 4);
}

#[test]
fn frame_pointers_work_like_memory_pointers() {
    let src = "proc fill(p: @u8, n: u64)\n for i in 0 .. n do p[i] <- (i * 3) as u8 end\nend\nproc sum(p: frame@u8, n: u64) -> u64\n var s: u64 = 0\n for i in 0 .. n do s <- s + p[i] as u64 end\n return s\nend\nproc kmain(u: u64) -> u64 in boot\n var buf: [u8; 5]\n fill(&buf[0], 5)\n q = &buf[2]\n q^ <- q^ + 100\n return sum(&buf[0], 5)\nend\n";
    assert_eq!(run_program(src), 0 + 3 + 106 + 9 + 12);
}

const SECRET_PROGRAM: &str = "record Cell
 s: secret i32
 be: secret u16be
end
static key: [secret u8; 4] = [1, 2, 3, 4]
static cell: Cell
proc mix(k: secret@u8, n: u64) -> secret u32
 var acc: secret u32 = 0
 for i in 0 .. n do
 acc <- (acc << 3 xor k[i] as u32) + 7
 end
 return acc
end
proc ct_is_zero(d: secret u32) -> secret u32
 return ((d | (0 - d)) >> 31) xor 1
end
proc kmain(u: u64) -> u64 in boot
 m = mix(&key[0], 4)
 var tmp: [secret u8; 4]
 for i in 0 .. 4 do tmp[i] <- (i + 1) as u8 end
 z = ct_is_zero(m xor mix(&tmp[0], 4))
 cell.s <- -5
 cell.be <- 0x1234
 b = trust @u8 &cell
 var ok: u64 = 0
 if trust i64 (cell.s as i64) == -5 then ok <- ok + 1 end
 if b[4] == 0x12 and b[5] == 0x34 and trust u16 cell.be == 0x1234 then ok <- ok + 1 end
 return trust u64 m * 100 + trust u64 z * 10 + ok
end
";

fn compile(src: &str) -> (super::sema::Checked, Vec<u8>) {
    let mut id = 0;
    let prog = parse_source(src, "test.tmxl", &mut id).unwrap_or_else(|e| panic!("{}", e));
    let c = check(&prog, Path::new(".")).unwrap_or_else(|e| panic!("{}", e));
    let out = generate(&c, 0, 0, EntryKind::Host, false).unwrap_or_else(|e| panic!("{}", e));
    (c, out.blob)
}

#[test]
fn secret_values_compute_and_declassify() {
    let mut acc: u32 = 0;
    for k in 1..=4u32 {
        acc = ((acc << 3) ^ k).wrapping_add(7);
    }
    assert_eq!(run_program(SECRET_PROGRAM), acc as u64 * 100 + 10 + 2);
    let (c, _) = compile(SECRET_PROGRAM);
    assert_eq!((c.declassify_count, c.secret_stores, c.secret_escapes, c.frame_escapes), (4, 0, 0, 1));
}

#[test]
fn the_secret_label_does_not_change_the_code() {
    let plain = SECRET_PROGRAM.replace("secret@", "@").replace("secret ", "");
    assert!(!plain.contains("secret"));
    let (labeled, labeled_blob) = compile(SECRET_PROGRAM);
    let (unlabeled, unlabeled_blob) = compile(&plain);
    assert_eq!(labeled.trust_count, unlabeled.trust_count);
    assert_eq!(unlabeled.declassify_count, 0);
    assert_eq!(labeled_blob, unlabeled_blob);
}

#[test]
fn stores_to_narrow_locals_write_the_whole_slot() {
    assert_eq!(run("var c: i32 = 0x7FFFFFFF\n c <- c + 1\n return (c < 0) as u64"), 1);
    assert_eq!(run("var x: i32 = 5\n x <- -1\n return (x == -1) as u64 + (x as i64 == -1) as u64"), 2);
    assert_eq!(run("var y: i32 = -1\n y <- 5\n return (y == 5) as u64 + (y as u64 == 5) as u64"), 2);
}

#[test]
fn narrow_locals_read_back_through_pointers() {
    assert_eq!(run("var x: i32 = 5\n p = &x\n p^ <- -1\n return (x == -1) as u64"), 1);
    assert_eq!(run("var c: i32 = -1\n p = &c\n p^ <- 5\n return (c == 5) as u64 + (c as u64 == 5) as u64"), 2);
    assert_eq!(run("var b: u8 = 7\n var w: u16 = 0xFFFF\n p = &w\n p^ <- 2\n return b as u64 * 10 + w as u64"), 72);
}

const UNION_PROGRAM: &str = "record Pair
 a: u64
 b: u64
end
union Shape
 Circle: u64
 Rect: @Pair
 Small: u8
 Neg: i32
 Empty
end
record Node
 kind: Shape
 next: u64
end
static shape: Shape
static pair: Pair
static nodes: [Node; 3]
proc area(s: @Shape) -> u64
 match s
 case Circle(r) then return r * r
 case Rect(p) then return p.a * p.b
 case Small(b) then return b as u64 + 1000
 case Neg(n) then
  if n == -5 then return 7 end
  return 8
 case Empty then return 0
 end
 return 99
end
proc kmain(u: u64) -> u64 in boot
 pair.a <- 3
 pair.b <- 4
 shape <- Shape.Rect(&pair)
 var s: Shape
 var zero = (s is Circle) as u64
 s <- Shape.Circle(5)
 var total = area(&shape) + area(&s)
 q = &s
 var b: u8 = 250
 q^ <- Shape.Small(b + 10)
 total <- total + area(q)
 s <- Shape.Neg(-5)
 total <- total + area(&s)
 for i in 0 .. 3 do nodes[i].kind <- Shape.Circle(i + 1) end
 nodes[1].kind <- Shape.Empty
 var count: u64 = 0
 for i in 0 .. 3 do
  match nodes[i].kind
  case Circle(r) then count <- count + r * 10
  else count <- count + 1
  end
 end
 var flags: u64 = 0
 if shape is Rect then flags <- flags + 1 end
 if not (q is Circle) and q is Neg then flags <- flags + 2 end
 if nodes[1].kind is Empty and not (nodes[2].kind is Empty) then flags <- flags + 4 end
 return zero * 10000000 + total * 10000 + count * 100 + flags
end
";

#[test]
fn unions_hold_cases_in_statics_locals_and_fields() {
    let total = 12 + 25 + 1004 + 7;
    let count = 10 + 1 + 30;
    assert_eq!(run_program(UNION_PROGRAM), 10000000 + total * 10000 + count * 100 + 7);
    let (c, _) = compile(UNION_PROGRAM);
    assert_eq!(c.frame_escapes, 3);
}

fn find(blob: &[u8], pattern: &[u8]) -> bool {
    blob.windows(pattern.len()).any(|w| w == pattern)
}

#[test]
fn union_code_follows_the_contract_sequences() {
    let src = "union U\n A: u64\n B\nend\nstatic g: U\nproc kmain(u: u64) -> u64 in boot\n var s: U\n s <- U.A(7)\n g <- U.B\n var n: u64 = 0\n match s\n case A(x) then n <- x\n case B then n <- 2\n end\n var c: u8 = 3\n var h: u16 = 4\n var w: u32 = 5\n var i: i32 = -6\n return n + (g is B) as u64 + c as u64 + h as u64 + w as u64 + i as u64\nend\n";
    assert_eq!(run_program(src), 14);
    let (_, blob) = compile(src);
    let sequences: [(&str, &[u8]); 9] = [
        ("literal with payload: pop rcx; mov [rcx+8], rax; mov qword [rcx], 0", &[0x59, 0x48, 0x89, 0x41, 0x08, 0x48, 0xC7, 0x01, 0, 0, 0, 0]),
        ("literal without payload: push rax; pop rcx; mov qword [rcx], 1", &[0x50, 0x59, 0x48, 0xC7, 0x01, 1, 0, 0, 0]),
        ("match subject: lea rax, [rbp-0x10]; mov [rbp-0x20], rax", &[0x48, 0x8D, 0x45, 0xF0, 0x48, 0x89, 0x45, 0xE0]),
        ("match arm: mov rax, [rbp-0x20]; cmp qword [rax], 0; jne", &[0x48, 0x8B, 0x45, 0xE0, 0x48, 0x81, 0x38, 0, 0, 0, 0, 0x0F, 0x85]),
        ("binding: mov rax, [rax+8]; mov [rbp-0x28], rax", &[0x48, 0x8B, 0x40, 0x08, 0x48, 0x89, 0x45, 0xD8]),
        ("is: cmp qword [rax], 1; sete al; movzx eax, al", &[0x48, 0x81, 0x38, 1, 0, 0, 0, 0x0F, 0x94, 0xC0, 0x0F, 0xB6, 0xC0]),
        ("u8 local: movzx eax, byte [rbp-0x30]", &[0x0F, 0xB6, 0x45, 0xD0]),
        ("u16 local: movzx eax, word [rbp-0x38]", &[0x0F, 0xB7, 0x45, 0xC8]),
        ("i32 local: movsxd rax, dword [rbp-0x48]", &[0x48, 0x63, 0x45, 0xB8]),
    ];
    for (what, bytes) in sequences {
        assert!(find(&blob, bytes), "missing {}", what);
    }
    assert!(find(&blob, &[0x8B, 0x45, 0xC0]) && !find(&blob, &[0x48, 0x8B, 0x45, 0xC0]), "missing u32 local: mov eax, [rbp-0x40]");
}

const NAMED_PROGRAM: &str = "type BlobIx = u64
type ProcIx = u64
type Tiny = u8
type Delta = i32
record Entry
 blob: BlobIx
 tiny: Tiny
 delta: Delta
end
union Ref
 Blob: BlobIx
 Proc: ProcIx
 Nothing
end
const FIRST: BlobIx = 3
static entries: [Entry; 4]
static sizes: [Tiny; 4] = [10, 20, 30, 250]
static refs: [Ref; 3]
proc blob_of(e: @Entry) -> BlobIx
 return e.blob
end
proc bump(t: Tiny) -> Tiny
 return t + 10
end
proc ref_value(r: @Ref) -> u64
 match r
 case Blob(b) then return b as u64 + 100
 case Proc(p) then return p as u64 + 200
 case Nothing then return 0
 end
 return 9
end
proc kmain(u: u64) -> u64 in boot
 for i in 0 .. 4 do
  entries[i].blob <- i as BlobIx + FIRST
  entries[i].tiny <- bump(sizes[i])
  entries[i].delta <- i as Delta - 2
 end
 var sum: BlobIx = 0
 for b in 0 as BlobIx .. 4 do
  sum <- sum + blob_of(&entries[b])
 end
 var neg: u64 = 0
 for i in 0 .. 4 do
  if entries[i].delta < 0 then neg <- neg + 1 end
 end
 refs[0] <- Ref.Blob(FIRST + 1)
 refs[1] <- Ref.Proc(7)
 refs[2] <- Ref.Nothing
 var refsum: u64 = 0
 for i in 0 .. 3 do refsum <- refsum + ref_value(&refs[i]) end
 last = entries[3].tiny
 big = sum > 17 and last == 4 and FIRST as ProcIx == 3
 return sum as u64 * 1000000 + last as u64 * 10000 + neg * 1000 + refsum + big as u64 * 10000000000
end
";

#[test]
fn named_types_compute_compare_and_convert() {
    assert_eq!(run_program(NAMED_PROGRAM), 10000000000 + 18 * 1000000 + 4 * 10000 + 2 * 1000 + 311);
}

#[test]
fn named_types_do_not_change_the_code() {
    let base: String = NAMED_PROGRAM
        .lines()
        .filter(|l| !l.starts_with("type "))
        .map(|l| format!("{}\n", l.replace("BlobIx", "u64").replace("ProcIx", "u64").replace("Tiny", "u8").replace("Delta", "i32")))
        .collect();
    assert!(!base.contains("type ") && base.contains("blob: u64"));
    let (named, named_blob) = compile(NAMED_PROGRAM);
    let (plain, plain_blob) = compile(&base);
    assert_eq!((named.named.len(), plain.named.len()), (4, 0));
    assert_eq!(named_blob, plain_blob);
}

const MATCH_FORMS_PROGRAM: &str = "union Op
 Add: u64
 Sub: u64
 Neg
 Nop
 Halt
end
static ops: [Op; 6]
proc kind(o: @Op) -> u64
 match o
 case Add, Sub then return 1
 case Neg, Nop then return 2
 case Halt then return 3
 end
 return 9
end
proc arg(o: @Op) -> u64
 if o is Add(x) then
  return x
 elif o is Sub(y) then
  return 1000 - y
 elif o is Neg then
  return 7
 end
 return 0
end
proc kmain(u: u64) -> u64 in boot
 ops[0] <- Op.Add(5)
 ops[1] <- Op.Sub(10)
 ops[2] <- Op.Neg
 ops[3] <- Op.Nop
 ops[4] <- Op.Halt
 ops[5] <- Op.Add(40)
 var kinds: u64 = 0
 var args: u64 = 0
 for i in 0 .. 6 do
  kinds <- kinds * 10 + kind(&ops[i])
  args <- args + arg(&ops[i])
 end
 var s: Op
 s <- Op.Sub(1)
 var local: u64 = 0
 if s is Add(a) then local <- 1
 elif s is Sub(b) then local <- b + 50
 else local <- 3
 end
 match s
 case Neg, Halt then local <- 0
 case Add, Sub, Nop then local <- local + 100
 end
 return kinds * 10000000 + args * 1000 + local
end
";

#[test]
fn multi_case_arms_and_is_bindings_run() {
    assert_eq!(run_program(MATCH_FORMS_PROGRAM), 112231 * 10000000 + 1042 * 1000 + 151);
}

/// Whether `a`, then `gap` arbitrary bytes, then `b` occur in the blob.
fn find_gapped(blob: &[u8], a: &[u8], gap: usize, b: &[u8]) -> bool {
    let n = a.len() + gap + b.len();
    blob.windows(n).any(|w| &w[..a.len()] == a && &w[a.len() + gap..] == b)
}

#[test]
fn match_form_code_follows_the_contract_sequences() {
    let src = "union U\n A: u64\n B\n C\nend\nproc kmain(u: u64) -> u64 in boot\n var s: U\n s <- U.A(7)\n var n: u64 = 0\n match s\n case B, C then n <- 1\n case A then n <- 2\n end\n if n == 0 then n <- 5\n elif s is A(x) then n <- n + x\n end\n return n\nend\n";
    assert_eq!(run_program(src), 9);
    let (_, blob) = compile(src);
    let multi: &[u8] = &[
        0x48, 0x8B, 0x45, 0xE0, 0x48, 0x81, 0x38, 1, 0, 0, 0, 0x0F, 0x84, 0x12, 0, 0, 0, 0x48, 0x81, 0x38, 2, 0, 0, 0, 0x0F, 0x84, 5, 0, 0,
        0, 0xE9,
    ];
    assert!(find(&blob, multi), "missing multi-case arm: mov rax, [rbp-0x20]; cmp qword [rax], 1; je; cmp qword [rax], 2; je; jmp");
    let single: &[u8] = &[0x48, 0x8B, 0x45, 0xE0, 0x48, 0x81, 0x38, 0, 0, 0, 0, 0x0F, 0x85];
    assert!(find(&blob, single), "missing single-case arm: mov rax, [rbp-0x20]; cmp qword [rax], 0; jne");
    let head: &[u8] = &[0x48, 0x8D, 0x45, 0xF0, 0x48, 0x81, 0x38, 0, 0, 0, 0, 0x0F, 0x85];
    let bind: &[u8] = &[0x48, 0x8B, 0x40, 0x08, 0x48, 0x89, 0x45, 0xD8, 0x48, 0x8D, 0x45, 0xE8];
    assert!(
        find_gapped(&blob, head, 4, bind),
        "missing is-binding: lea rax, [rbp-0x10]; cmp qword [rax], 0; jne; mov rax, [rax+8]; mov [rbp-0x28], rax; lea rax, [rbp-0x18]"
    );
}

pub(super) fn generate_mode(src: &str, restricted: bool) -> Output {
    let mut id = 0;
    let prog = parse_source(src, "test.tmxl", &mut id).unwrap_or_else(|e| panic!("{}", e));
    let c = check_with(&prog, Path::new("."), false, restricted).unwrap_or_else(|e| panic!("{}", e));
    generate(&c, 0, 0, EntryKind::Host, restricted).unwrap_or_else(|e| panic!("{}", e))
}

const SYS_WRITE_PROGRAM: &str = "static msg: str = \"hello from TamXOs\\n\"
proc out(p: @u8, n: u64) -> u64
    return sys.write(p, n)
end
proc kmain(u: u64) -> u64 in boot
    var r: u64 = 99
    r <- out(&msg.bytes[0], msg.len)
    return r * 100 + 7
end
";

#[test]
fn sys_write_returns_zero_on_the_host() {
    assert_eq!(run_program(SYS_WRITE_PROGRAM), 7);
    assert_eq!(host::run(&generate_mode(SYS_WRITE_PROGRAM, true)).unwrap_or_else(|e| panic!("{}", e)), 7);
    let thunk = "proc kmain(u: u64) -> u64 in boot\n    t = trust @u8 sys_services\n    if trust u64 t <= trust u64 &sys_services then return 1 end\n    if t[0] != 0x31 or t[1] != 0xC0 or t[2] != 0xC3 then return 2 end\n    return 0\nend\n";
    assert_eq!(run_program(thunk), 0);
}

#[test]
fn sys_write_follows_the_contract_sequence() {
    let out = generate_mode(SYS_WRITE_PROGRAM, false);
    let head: &[u8] = &[0x48, 0x8B, 0x45, 0x18, 0x50, 0x48, 0x8B, 0x45, 0x10, 0x50, 0x48, 0x8D, 0x05];
    let tail: &[u8] = &[0x48, 0x8B, 0x00, 0xFF, 0xD0, 0x48, 0x83, 0xC4, 0x10];
    let n = head.len() + 4 + tail.len();
    let at = out
        .blob
        .windows(n)
        .position(|w| &w[..head.len()] == head && &w[head.len() + 4..] == tail)
        .expect("missing sys.write: push p; push n; lea rax, [rip + sys_services]; mov rax, [rax]; call rax; add rsp, 16");
    let disp_at = at + head.len();
    let disp = i32::from_le_bytes(out.blob[disp_at..disp_at + 4].try_into().unwrap()) as i64;
    let slot = out.symbols.iter().find(|(name, _)| name == "sys_services").map(|(_, v)| *v).unwrap();
    assert_eq!((disp_at + 4) as i64 + disp, slot as i64);
    assert!(slot as usize >= out.blob.len(), "sys_services lies in the bss");
}
