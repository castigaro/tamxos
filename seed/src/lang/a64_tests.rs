//! The AArch64 emitter's sequences and fixups, without QEMU (ADR 0130); `scripts/arm-host-test.ps1` runs programs.

use super::codegen::{EntryKind, Output, generate_for};
use super::parse_source;
use super::sema::check_for;
use crate::target::Target;
use std::path::Path;

const BASE: u64 = 0x4020_0000;

fn a64(src: &str) -> Output {
    let mut id = 0;
    let prog = parse_source(src, "test.tmxl", &mut id).unwrap();
    let c = check_for(&prog, Path::new("."), false, false, Target::Aarch64).unwrap_or_else(|e| panic!("{}", e));
    generate_for(&c, Target::Aarch64, BASE, 0, EntryKind::Host, false).unwrap_or_else(|e| panic!("{}", e))
}

/// The listing's instructions without their addresses, from the line `-- proc name` on to the next procedure.
fn proc_lines(out: &Output, name: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut inside = false;
    for l in out.listing.lines() {
        if l.starts_with("-- ") {
            inside = l == format!("-- proc {}", name);
            continue;
        }
        if inside {
            lines.push(l.get(10..).unwrap_or("").to_string());
        }
    }
    lines
}

/// The words follow each other in the procedure's listing.
fn has_run(out: &Output, name: &str, run: &[&str]) {
    let lines = proc_lines(out, name);
    let found = lines.windows(run.len()).any(|w| w.iter().zip(run).all(|(a, b)| a == b));
    assert!(found, "{:?} not in proc {}:\n{}", run, name, lines.join("\n"));
}

fn word(out: &Output, pos: usize) -> u32 {
    u32::from_le_bytes(out.blob[pos..pos + 4].try_into().unwrap())
}

#[test]
fn entry_frames_and_calls() {
    let out = a64("proc f(a: u64, b: u64) -> u64 in any\n    var t: u64 = a\n    return t - b\nend\nproc kmain(u: u64) -> u64 in boot\n    return f(7, 2)\nend\n");
    let lines: Vec<String> = out.listing.lines().skip(1).take(7).map(|l| l[10..].to_string()).collect();
    assert_eq!(lines[..3], ["stp x29, x30, [sp, #-0x10]!", "mov x29, sp", "str xzr, [sp, #-0x10]!"]);
    assert!(lines[3].starts_with("bl "), "{}", lines[3]);
    assert_eq!(lines[4..], ["add sp, sp, #0x10", "ldp x29, x30, [sp], #0x10", "ret"]);
    has_run(&out, "f", &["stp x29, x30, [sp, #-0x10]!", "mov x29, sp", "sub sp, sp, #0x10", "ldr x0, [x29, #0x20]", "str x0, [x29, #-8]"]);
    has_run(&out, "f", &["ldr x0, [x29, #-8]", "ldr x1, [x29, #0x10]", "sub x0, x0, x1"]);
    has_run(&out, "f", &["mov sp, x29", "ldp x29, x30, [sp], #0x10", "ret"]);
    has_run(&out, "kmain", &["mov x0, #7", "mov x1, #2", "str x0, [sp, #-0x10]!", "str x1, [sp, #-0x10]!"]);
    has_run(&out, "kmain", &["add sp, sp, #0x20"]);
}

#[test]
fn constants_take_one_to_four_instructions() {
    let out = a64("proc kmain(u: u64) -> u64 in boot\n    a = u + 0x12345678\n    b = u + 0xFFFFFFFFFFFF1234\n    c = u + 0xFF00FF00FF00FF00\n    return a + b + c + 0x1234000000005678\nend\n");
    has_run(&out, "kmain", &["movz x1, #0x5678", "movk x1, #0x1234, lsl #16"]);
    has_run(&out, "kmain", &["mov x1, #-0xEDCC"]);
    has_run(&out, "kmain", &["mov x1, #-0xFF00FF00FF0100"]);
    has_run(&out, "kmain", &["movz x1, #0x5678", "movk x1, #0x1234, lsl #48"]);
}

#[test]
fn big_frames_reach_their_slots_through_x16() {
    let out = a64("proc kmain(u: u64) -> u64 in boot\n    var buf: [u8; 5000]\n    var n: u64 = 3\n    buf[4999] <- 1\n    return n + buf[4999] as u64\nend\n");
    has_run(&out, "kmain", &["mov x29, sp", "sub sp, sp, #1, lsl #12", "sub sp, sp, #0x390"]);
    has_run(&out, "kmain", &["mov x0, #3", "sub x16, x29, #1, lsl #12", "sub x16, x16, #0x390", "str x0, [x16]"]);
}

#[test]
fn mmio_accesses_have_barriers() {
    let out = a64("proc f(r: mmio@u32) -> u32 in any\n    r[1] <- 5\n    return r[0]\nend\nproc kmain(u: u64) -> u64 in boot\n    return 0\nend\n");
    has_run(&out, "f", &["mov x1, #5", "dmb oshst", "str w1, [x0]"]);
    has_run(&out, "f", &["ldr w0, [x0]", "dmb oshld"]);
}

#[test]
fn atomics_are_exclusive_loops() {
    let out = a64("static w: u64\nproc kmain(u: u64) -> u64 in boot\n    atomic.store(&w, 4)\n    old = atomic.add(&w, 3)\n    if atomic.cas(&w, 7, 9) then return old end\n    return atomic.load(&w) + atomic.swap(&w, 1)\nend\n");
    has_run(&out, "kmain", &["stlr x1, [x0]", "dmb ish"]);
    has_run(&out, "kmain", &["ldxr x2, [x0]", "add x3, x2, x1", "stlxr w4, x3, [x0]"]);
    has_run(&out, "kmain", &["ldxr x3, [x0]", "cmp x3, x1"]);
    has_run(&out, "kmain", &["clrex", "dmb ish", "mov x0, #0"]);
    has_run(&out, "kmain", &["ldar x0, [x0]"]);
    has_run(&out, "kmain", &["ldxr x2, [x0]", "stlxr w4, x1, [x0]"]);
}

#[test]
fn division_by_zero_breaks() {
    let out = a64("proc f(a: i64, b: i64) -> i64 in any\n    return a / b + a % b\nend\nproc kmain(u: u64) -> u64 in boot\n    return 0\nend\n");
    has_run(&out, "f", &["cbnz x1, $+0", "brk #0xD1", "sdiv x0, x0, x1"]);
    has_run(&out, "f", &["cbnz x0, $+0", "brk #0xD1", "sdiv x2, x1, x0", "msub x0, x2, x0, x1"]);
}

#[test]
fn narrow_values_and_big_endian_storage() {
    let out = a64("record H\n    port: u16be\n    seq: u32be\nend\nproc f(h: @H, k: i32) -> u64 in any\n    h.seq <- 9\n    x = (k as u64 + 300) as u8\n    return h.port as u64 + x as u64 + k as u64\nend\nproc kmain(u: u64) -> u64 in boot\n    return 0\nend\n");
    has_run(&out, "f", &["mov x1, #9", "rev w1, w1", "str w1, [x0]"]);
    has_run(&out, "f", &["ldrh w0, [x0]", "rev16 w0, w0"]);
    has_run(&out, "f", &["uxtb w0, w0"]);
}

#[test]
fn small_signed_values_load_and_extend() {
    let out = a64("proc f(p: @i8, q: @i16, x: i64, g: f64) -> i64 in any\n    var l: i8 = p^\n    a = x as i8\n    b = x as i16\n    c = g as i8\n    return l as i64 + q^ as i64 + a as i64 + b as i64 + c as i64\nend\nproc kmain(u: u64) -> u64 in boot\n    return 0\nend\n");
    has_run(&out, "f", &["ldrsb x0, [x0]", "str x0, [x29, #-8]"]);
    has_run(&out, "f", &["ldr x0, [x29, #0x20]", "sxtb x0, w0"]);
    has_run(&out, "f", &["ldr x0, [x29, #0x20]", "sxth x0, w0"]);
    has_run(&out, "f", &["fcvtzs x0, d0", "mov x16, #0x7F", "cmp x0, x16", "csel x0, x0, x16, le", "mov x16, #-0x80", "cmp x0, x16", "csel x0, x0, x16, ge", "sxtb x0, w0"]);
    has_run(&out, "f", &["ldrsb x0, [x29, #-8]", "ldr x1, [x29, #0x30]", "ldrsh x1, [x1]"]);
    has_run(&out, "f", &["ldrsh x1, [x29, #-0x18]"]);
}

#[test]
fn stepped_loops_and_value_matches() {
    let out = a64("proc f(n: u64) -> u64 in any\n    var s: u64 = 0\n    for i in 0 .. n by 3 reverse do\n        s += i\n    end\n    match s\n    case 7 then s <- 1\n    case 0x10000 ..= 0x10FFF, 5 then s <- 2\n    else\n    end\n    return s\nend\nproc kmain(u: u64) -> u64 in boot\n    return 0\nend\n");
    has_run(&out, "f", &["ldr x0, [x29, #-0x18]", "ldr x1, [x29, #-0x10]", "cmp x0, x1", "b.hs $+0", "sub x1, x1, #1", "str x1, [x29, #-0x10]"]);
    has_run(&out, "f", &["ldr x0, [x29, #-0x10]", "ldr x1, [x29, #-0x18]", "sub x1, x0, x1", "cmp x1, #3", "b.lo $+0", "sub x0, x0, #3", "str x0, [x29, #-0x10]", "b $+0"]);
    has_run(&out, "f", &["ldr x0, [x29, #-0x20]", "cmp x0, #7", "b.eq $+0", "b $+0"]);
    has_run(&out, "f", &["sub x16, x0, #0x10, lsl #12", "mov x17, #0x1000", "cmp x16, x17", "b.lo $+0", "cmp x0, #5", "b.eq $+0"]);
}

/// The top of the machine stays in registers (ADR 0145): an f64 in d registers, a left operand popped by the operator, a held-back push for a value that needs no push, and the stores, index checks and the union's words from the registers they lie in.
#[test]
fn the_top_of_the_machine_stays_in_registers() {
    let out = a64("static buf: [u64; 8]
union U
    none
    some : u64
end
static w: U
proc f(p: @f64, n: u64) -> f64 in any
    var s: f64 = 0.0
    for i in 0 .. n do
        s <- s + p[i] * p[i]
    end
    return -s
end
proc g(i: u64, v: u64) -> u64 in any
    buf[i] <- v
    w <- U.some(v)
    return buf[i] + (v as f64 / 2.0) as u64
end
proc kmain(u: u64) -> u64 in boot
    return 0
end
");
    has_run(&out, "f", &["sub x0, x29, #8", "ldr d1, [x29, #-8]", "str x0, [sp, #-0x10]!"]);
    has_run(&out, "f", &["ldr d0, [x0]", "ldr d1, [sp], #0x10", "fmul d0, d1, d0", "ldr d1, [sp], #0x10", "fadd d0, d1, d0", "ldr x1, [sp], #0x10", "str d0, [x1]"]);
    has_run(&out, "f", &["ldr d0, [x29, #-8]", "fneg d0, d0", "fmov x0, d0", "b $+0"]);
    has_run(&out, "g", &["ldr x1, [x29, #0x20]", "cmp x1, #8", "b.hs $+0", "lsl x1, x1, #3", "add x0, x1, x0", "ldr x1, [x29, #0x10]", "str x1, [x0]"]);
    has_run(&out, "g", &["ldr x1, [x29, #0x10]", "str x1, [x0, #8]", "mov x16, #1", "str x16, [x0]"]);
    has_run(&out, "g", &["ucvtf d1, x1", "str x0, [sp, #-0x10]!", "mov x0, #0x4000000000000000", "fmov d0, x0", "fdiv d0, d1, d0", "fcvtzu x0, d0", "ldr x1, [sp], #0x10", "add x0, x1, x0"]);
    has_run(&out, "g", &["mov x0, x1", "mov x1, #0xF", "mov x2, #8"]);
}

#[test]
fn adrp_and_add_resolve_to_the_static() {
    let out = a64("static pad: [u8; 70000]\nstatic n: u64 = 5\nproc kmain(u: u64) -> u64 in boot\n    return n\nend\n");
    let n = out.symbols.iter().find(|(s, _)| s == "n").unwrap().1;
    let at = out.listing.lines().find(|l| l.get(10..).is_some_and(|t| t.starts_with("adrp x0"))).map(|l| usize::from_str_radix(&l[..8], 16).unwrap()).unwrap();
    let adrp = word(&out, at);
    let pages = (((adrp >> 5) & 0x7FFFF) << 2 | (adrp >> 29) & 3) as i64;
    let pc = BASE + at as u64;
    assert_eq!((pc & !0xFFF) as i64 + (pages << 12), ((BASE + n) & !0xFFF) as i64);
    let add = word(&out, at + 4);
    assert_eq!(add & 0xFFC0_0000, 0x9100_0000);
    assert_eq!(((add >> 10) & 0xFFF) as u64, (BASE + n) & 0xFFF);
}

#[test]
fn load_addresses_lie_on_pages() {
    let mut id = 0;
    let prog = parse_source("proc kmain(u: u64) -> u64 in boot\n    return 0\nend\n", "test.tmxl", &mut id).unwrap();
    let c = check_for(&prog, Path::new("."), false, false, Target::Aarch64).unwrap();
    let e = generate_for(&c, Target::Aarch64, 0x4020_0010, 0, EntryKind::Host, false).err();
    assert_eq!(e.as_deref(), Some("an aarch64 image loads at a 4 KiB boundary"));
}

#[test]
fn the_boot_stub_zeroes_bss_and_stack_and_passes_x0_to_kmain() {
    let mut id = 0;
    let prog = parse_source("static big: [u8; 1000000]\nproc kmain(dtb: u64) in boot\n    big[0] <- dtb as u8\nend\n", "test.tmxl", &mut id).unwrap();
    let c = check_for(&prog, Path::new("."), false, false, Target::Aarch64).unwrap();
    let out = generate_for(&c, Target::Aarch64, BASE, 65536, EntryKind::Boot, false).unwrap();
    let qwords = out.bss_size.div_ceil(8);
    assert!(qwords > 0xFFFF, "the count needs both halves");
    assert_eq!(word(&out, 0), 0xAA00_03F3);
    assert_eq!(word(&out, 12), 0xD280_0001 | ((qwords & 0xFFFF) as u32) << 5);
    assert_eq!(word(&out, 16), 0xF2A0_0001 | ((qwords >> 16) as u32) << 5);
    let lines: Vec<&str> = out.listing.lines().map(|l| l.get(10..).unwrap_or("")).collect();
    for want in ["str xzr, [x0], #8", "subs x1, x1, #1", "mov sp, x2", "str x19, [sp, #-0x10]!", "wfi"] {
        assert!(lines.contains(&want), "{} not in the stub:\n{}", want, out.listing);
    }
    let stack_top = out.symbols.iter().find(|(s, _)| s == "stack_top").unwrap().1;
    let bss_start = out.symbols.iter().find(|(s, _)| s == "bss_start").unwrap().1;
    assert_eq!(stack_top - bss_start, out.bss_size);
    assert_eq!(stack_top % 16, 0);
}

#[test]
fn asm_bodies_align_from_the_code_start() {
    let out = a64("proc kmain(u: u64) -> u64 in boot\n    return table_at()\nend\nasm proc table_at() -> u64\n    adr x0, .table\n    ret\n    align 64\n.table:\n    dq 0x1122334455667788\nend\n");
    let start = out.symbols.iter().find(|(s, _)| s == "table_at").unwrap().1 as usize;
    let at = out.blob.windows(8).position(|w| w == 0x1122_3344_5566_7788u64.to_le_bytes()).unwrap();
    assert_ne!(start % 64, 0, "the body starts off the boundary");
    assert_eq!(at % 64, 0);
    let adr = word(&out, start);
    let imm = ((adr >> 5) & 0x7FFFF) << 2 | (adr >> 29) & 3;
    assert_eq!(start + imm as usize, at);
}

/// Writes the AArch64 bytes and meta hash of every snippet in `GEN_SNIPPETS` (lines `name<TAB>mode<TAB>hex of the source`) to `GEN_SNIPPETS_OUT` for kernel/tamxl/tests/gen_a64_test.tmxl; a snippet the seed refuses gets `ERR` and the message.
#[test]
#[ignore]
fn dump_gen_snippets() {
    let input = std::env::var("GEN_SNIPPETS").expect("GEN_SNIPPETS");
    let mut out = String::new();
    for line in std::fs::read_to_string(input).unwrap().lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        let (name, mode, hex) = (parts[0], parts[1], parts[2]);
        let src: Vec<u8> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
        let src = String::from_utf8(src).unwrap();
        let mut id = 0;
        let result = parse_source(&src, "test.tmxl", &mut id)
            .and_then(|prog| check_for(&prog, Path::new("."), false, false, Target::Aarch64))
            .and_then(|c| {
                let (entry, load, stack) = if mode == "boot" { (EntryKind::Boot, 0x100000, 65536) } else { (EntryKind::Host, 0, 0) };
                generate_for(&c, Target::Aarch64, load, stack, entry, mode == "sandbox")
            });
        match result {
            Ok(o) => {
                let put = |h: u64, v: u64| (h ^ v).wrapping_mul(0x100000001B3);
                let mut h: u64 = 0xCBF29CE484222325;
                h = put(h, o.bss_size);
                h = put(h, o.text_size as u64);
                h = put(h, o.abs_relocs.len() as u64);
                for (pos, target) in &o.abs_relocs {
                    h = put(h, *pos as u64);
                    h = put(h, *target);
                }
                h = put(h, o.symbols.len() as u64);
                for (sym, value) in &o.symbols {
                    h = put(h, sym.len() as u64);
                    for b in sym.bytes() {
                        h = put(h, b as u64);
                    }
                    h = put(h, *value);
                }
                let bytes: String = o.blob.iter().map(|b| format!("{:02X}", b)).collect();
                out.push_str(&format!("{}\t{}\t{}\t{:016X}\n", name, mode, bytes, h));
            }
            Err(e) => out.push_str(&format!("{}\t{}\tERR\t{}\n", name, mode, e.replace('\n', " "))),
        }
    }
    std::fs::write(std::env::var("GEN_SNIPPETS_OUT").expect("GEN_SNIPPETS_OUT"), out).unwrap();
}
