//! Tests of the AArch64 dialect: a program with labels and data, the operand forms, external symbols and the errors; `roundtrip` assembles QEMU's text of the encoder's words for scripts/a64-decode-test.ps1.

use super::*;
use crate::a64::RelKind;

const PC: i64 = 0x4020_0000;

fn asm(src: &str, org: i64) -> Assembled {
    assemble_a64(src, "test.asm", org, &|_| false).unwrap_or_else(|e| panic!("{}", e))
}

fn word_at(a: &Assembled, pos: usize) -> u32 {
    u32::from_le_bytes(a.bytes[pos..pos + 4].try_into().unwrap())
}

/// Assembles one line at PC and checks its word.
fn line(src: &str, word: u32) {
    let a = asm(src, PC);
    assert_eq!(a.bytes.len(), 4, "{}", src);
    assert_eq!(word_at(&a, 0), word, "{}: got {:08X}, expected {:08X}", src, word_at(&a, 0), word);
}

fn fails(src: &str, msg: &str) {
    match assemble_a64(src, "test.asm", PC, &|s| s == "ext") {
        Ok(_) => panic!("{} should fail", src),
        Err(e) => assert_eq!(e, msg, "{}", src),
    }
}

#[test]
fn a64_program_shape() {
    let src = "
start:
    mov x0, #0x10
.loop:
    subs x0, x0, #1
    b.ne .loop
    adr x1, msg
    bl done
done:
    ret
msg: db \"Hi\", 0
align 4
value: dq msg
COUNT equ 3
    movz x2, #COUNT
";
    let a = asm(src, 0x1000);
    assert_eq!(a.bytes.len(), 40);
    let words = [0xD280_0200, 0xF100_0400, 0x54FF_FFE1, 0x1000_0061, 0x9400_0001, 0xD65F_03C0];
    for (i, w) in words.iter().enumerate() {
        assert_eq!(word_at(&a, i * 4), *w, "word {}", i);
    }
    assert_eq!(&a.bytes[24..28], &[0x48, 0x69, 0x00, 0x00]);
    assert_eq!(&a.bytes[28..36], &0x1018u64.to_le_bytes());
    assert_eq!(word_at(&a, 36), 0xD280_0062);
    assert_eq!(symbol(&a, "start"), 0x1000);
    assert_eq!(symbol(&a, "start.loop"), 0x1004);
    assert_eq!(symbol(&a, "done"), 0x1014);
    assert_eq!(symbol(&a, "msg"), 0x1018);
    assert_eq!(symbol(&a, "value"), 0x101C);
    assert_eq!(symbol(&a, "COUNT"), 3);
    assert!(a.fixups.is_empty());
    assert!(a.listing.contains("00001008  E1 FF FF 54"), "{}", a.listing);
    assert!(a.listing.contains("b.ne .loop"));
}

fn symbol(a: &Assembled, name: &str) -> i64 {
    a.symbols.iter().find(|(n, _)| n == name).map(|(_, v)| *v).unwrap_or_else(|| panic!("no symbol {}", name))
}

#[test]
fn a64_operand_forms() {
    line("add x0, x1, #1", 0x9100_0420);
    line("add x0, x1, #1, lsl #12", 0x9140_0420);
    line("add sp, sp, #16", 0x9100_43FF);
    line("add x0, x1, w2, sxtw", 0x8B22_C020);
    line("add x0, x1, w2, uxtw #2", 0x8B22_4820);
    line("sub x0, sp, x2, lsl #3", 0xCB22_6FE0);
    line("cmp x0, #42", 0xF100_A81F);
    line("orr x0, x1, x2, lsl #4", 0xAA02_1020);
    line("eor w3, w4, w5, ror #8", 0x4AC5_2083);
    line("and x0, x1, #0xff", 0x9240_1C20);
    line("mov x29, sp", 0x9100_03FD);
    line("mov x0, x1", 0xAA01_03E0);
    line("mov x0, #0x1234", 0xD282_4680);
    line("mov w0, #-2", 0x1280_0020);
    line("mov x0, #0x5555555555555555", 0xB200_F3E0);
    line("movk x0, #0xbeef, lsl #16", 0xF2B7_DDE0);
    line("lsl x0, x1, #3", 0xD37D_F020);
    line("ubfx x0, x1, #4, #8", 0xD344_2C20);
    line("sxtw x0, w1", 0x9340_7C20);
    line("csel x0, x1, x2, eq", 0x9A82_0020);
    line("cset x0, eq", 0x9A9F_17E0);
    line("cinc x0, x1, cc", 0x9A81_2420);
    line("ldr x0, [x1]", 0xF940_0020);
    line("ldr x0, [x1, #8]", 0xF940_0420);
    line("ldr x0, [x1, #-8]", 0xF85F_8020);
    line("str x0, [sp, #-16]!", 0xF81F_0FE0);
    line("ldr x0, [sp], #16", 0xF841_07E0);
    line("ldr x0, [x1, x2]", 0xF862_6820);
    line("ldr x0, [x1, x2, lsl #3]", 0xF862_7820);
    line("ldr w0, [x1, w2, uxtw #2]", 0xB862_5820);
    line("ldrb w0, [x1, w2, uxtw]", 0x3862_4820);
    line("ldrsw x0, [x1, w2, sxtw #2]", 0xB8A2_D820);
    line("str x0, [x1, x2, sxtx]", 0xF822_E820);
    line("ldr q2, [x3, #16]", 0x3DC0_0462);
    line("stp x29, x30, [sp, #-16]!", 0xA9BF_7BFD);
    line("ldp x29, x30, [sp], #16", 0xA8C1_7BFD);
    line("stp q0, q1, [sp, #-32]!", 0xADBF_07E0);
    line("ldaxr x0, [x1]", 0xC85F_FC20);
    line("stlxr w2, x0, [x1]", 0xC802_FC20);
    line("ldxr x0, [x1, #0]", 0xC85F_7C20);
    line("b #0x40200008", 0x1400_0002);
    line("b.eq #0x40200008", 0x5400_0040);
    line("cbz x0, #0x40200008", 0xB400_0040);
    line("tbz w0, #3, #0x40200008", 0x3618_0040);
    line("adr x0, #0x40200010", 0x1000_0080);
    line("adrp x0, #0x40201000", 0xB000_0000);
    line("adrp x0, #0x40201234", 0xB000_0000);
    line("ldr x0, #0x40200100", 0x5800_0800);
    line("ret", 0xD65F_03C0);
    line("ret x1", 0xD65F_0020);
    line("svc #0x1234", 0xD402_4681);
    line("isb", 0xD503_3FDF);
    line("isb sy", 0xD503_3FDF);
    line("dsb ish", 0xD503_3B9F);
    line("dsb #11", 0xD503_3B9F);
    line("dmb ishld", 0xD503_39BF);
    line("mrs x0, currentel", 0xD538_4240);
    line("msr vbar_el1, x0", 0xD518_C000);
    line("mrs x0, s3_0_c15_c2_0", 0xD538_F200);
    line("msr daifset, #2", 0xD503_42DF);
    line("msr spsel, #1", 0xD500_41BF);
    line("tlbi vmalle1", 0xD508_871F);
    line("tlbi vae1, x0", 0xD508_8720);
    line("dc civac, x0", 0xD50B_7E20);
    line("ic iallu", 0xD508_751F);
    line("at s1e1r, x0", 0xD508_7800);
    line("fadd d0, d1, d2", 0x1E62_2820);
    line("fcmp s0, #0.0", 0x1E20_2008);
    line("fcmp d0, #0", 0x1E60_2008);
    line("fmov d0, x1", 0x9E67_0020);
    line("fcvtzs x0, d1", 0x9E78_0020);
    line("nop -- a comment", 0xD503_201F);
}

#[test]
fn a64_external_symbols() {
    let src = "bl f\nb f\nb.eq f\ncbz x0, f\ntbnz w1, #2, f\nadr x0, s + 8\nadrp x1, s\nldr x2, s\ndq s + 4\n";
    let a = assemble_a64(src, "test.asm", 0, &|n| n == "f" || n == "s").unwrap();
    let kinds: Vec<(usize, FixupKind, &str, i64)> = a.fixups.iter().map(|f| (f.pos, f.kind.clone(), f.symbol.as_str(), f.addend)).collect();
    assert_eq!(
        kinds,
        vec![
            (0, FixupKind::A64(RelKind::B26), "f", 0),
            (4, FixupKind::A64(RelKind::B26), "f", 0),
            (8, FixupKind::A64(RelKind::B19), "f", 0),
            (12, FixupKind::A64(RelKind::B19), "f", 0),
            (16, FixupKind::A64(RelKind::B14), "f", 0),
            (20, FixupKind::A64(RelKind::Adr), "s", 8),
            (24, FixupKind::A64(RelKind::Adrp), "s", 0),
            (28, FixupKind::A64(RelKind::B19), "s", 0),
            (32, FixupKind::Abs, "s", 4),
        ]
    );
    assert!(a.fixups.iter().all(|f| f.size == if f.kind == FixupKind::Abs { 8 } else { 4 }));
    let words = [0x9400_0000, 0x1400_0000, 0x5400_0000, 0xB400_0000, 0x3710_0001, 0x1000_0000, 0x9000_0001, 0x5800_0002];
    for (i, w) in words.iter().enumerate() {
        assert_eq!(word_at(&a, i * 4), *w, "word {}", i);
    }
    assert_eq!(&a.bytes[32..40], &[0; 8]);
}

#[test]
fn a64_errors() {
    fails("bits 64\n", "test.asm:1: bits is an x86 directive");
    fails("nop\nfrob x0\n", "test.asm:2: unknown instruction 'frob'");
    fails("rep movsb\n", "test.asm:1: unknown instruction 'rep'");
    fails("csel x0, x1, x2, maybe\n", "test.asm:1: unknown condition 'maybe'");
    fails("mrs x0, nosuch_el1\n", "test.asm:1: unknown system register 'nosuch_el1'");
    fails("dsb whenever\n", "test.asm:1: unknown barrier option 'whenever'");
    fails("dsb #16\n", "test.asm:1: barrier option out of range");
    fails("tlbi everything\n", "test.asm:1: unknown operation 'everything'");
    fails("dc iallu, x0\n", "test.asm:1: unknown operation 'iallu'");
    fails("mov x0, 5\n", "test.asm:1: immediates are written with '#'");
    fails("mov x0, banana\n", "test.asm:1: unknown operand 'banana'");
    fails("lsl x0, x1, lsl\n", "test.asm:1: lsl needs an amount");
    fails("add x0, x1, #ext\n", "test.asm:1: external symbols are only allowed as targets and in data");
    fails("ldr x0, [ext]\n", "test.asm: line 1: expected a base register, found 'ext'");
    fails("ldr x0, [x1]!\n", "test.asm: line 1: writeback needs an offset");
    fails("ldr x0, [x1, 8]\n", "test.asm: line 1: expected '#' or an index register, found number 8");
    fails("ldr x0, [x1, x2, foo]\n", "test.asm: line 1: expected an extend, found 'foo'");
    fails("ldr x0, [x1, x2, lsr #3]\n", "test.asm:1: expected an extend, found 'lsr'");
    fails("b nowhere\n", "test.asm:1: undefined symbol 'nowhere'");
    fails("add x0, x1, #5000\n", "test.asm:1: add x0, x1, #0x1388: immediate out of range");
    fails("adrp x0, #0x40100000000\n", "test.asm:1: adrp x0, $+0x400BFE00000: address out of range");
    fails("mov x0, rax\n", "test.asm:1: unknown operand 'rax'");
}

/// Assembles `pc<TAB>word<TAB>text` lines from the file in A64_ROUNDTRIP, each at its pc, and expects each word back.
#[test]
#[ignore]
fn roundtrip() {
    let path = std::env::var("A64_ROUNDTRIP").expect("A64_ROUNDTRIP names the input file");
    let mut bad = Vec::new();
    let text = std::fs::read_to_string(path).unwrap();
    for l in text.lines() {
        let f: Vec<&str> = l.splitn(3, '\t').collect();
        let pc = i64::from_str_radix(f[0], 16).unwrap();
        let word = u32::from_str_radix(f[1], 16).unwrap();
        match assemble_a64(f[2], "qemu", pc, &|_| false) {
            Ok(a) if a.bytes.len() == 4 && word_at(&a, 0) == word => {}
            Ok(a) => bad.push(format!("{:08x} {}: assembled {:02X?}", word, f[2], a.bytes)),
            Err(e) => bad.push(format!("{:08x} {}: {}", word, f[2], e)),
        }
    }
    assert!(bad.is_empty(), "{} of {} lines differ:\n{}", bad.len(), text.lines().count(), bad.join("\n"));
}
