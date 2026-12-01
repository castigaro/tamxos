//! Encoder test vectors derived by hand from the Intel SDM opcode tables.

use super::types::regs::*;
use super::*;

const L: Mode = Mode::Long64;
const P: Mode = Mode::Prot32;
const R: Mode = Mode::Real16;

fn r(x: Reg) -> Operand {
    Operand::Reg(x)
}

fn m(x: Mem) -> Operand {
    Operand::Mem(x)
}

fn i(v: i64) -> Operand {
    Operand::imm(v)
}

fn enc(mode: Mode, mn: Mn, ops: &[Operand]) -> (Vec<u8>, Encoded) {
    let mut out = Vec::new();
    let info = encode(mode, mn, ops, &mut out).unwrap_or_else(|e| panic!("{}", e));
    (out, info)
}

fn check(mode: Mode, mn: Mn, ops: &[Operand], expect: &[u8]) {
    let (got, info) = enc(mode, mn, ops);
    assert_eq!(got, expect, "{} in {:?}", text(mn, ops), mode);
    assert_eq!(info.len, expect.len(), "length of {}", text(mn, ops));
}

fn fails(mode: Mode, mn: Mn, ops: &[Operand]) {
    let mut out = Vec::new();
    assert!(encode(mode, mn, ops, &mut out).is_err(), "{} in {:?} should fail", text(mn, ops), mode);
}

#[test]
fn mov_register_to_register() {
    check(L, Mn::Mov, &[r(RAX), r(RCX)], &[0x48, 0x89, 0xC8]);
    check(L, Mn::Mov, &[r(EAX), r(ECX)], &[0x89, 0xC8]);
    check(L, Mn::Mov, &[r(AX), r(CX)], &[0x66, 0x89, 0xC8]);
    check(L, Mn::Mov, &[r(AL), r(CL)], &[0x88, 0xC8]);
    check(L, Mn::Mov, &[r(R8), r(RAX)], &[0x49, 0x89, 0xC0]);
    check(L, Mn::Mov, &[r(RAX), r(R9)], &[0x4C, 0x89, 0xC8]);
    check(L, Mn::Mov, &[r(R8B), r(AL)], &[0x41, 0x88, 0xC0]);
    check(L, Mn::Mov, &[r(RSP), r(RBP)], &[0x48, 0x89, 0xEC]);
    check(L, Mn::Mov, &[r(RBP), r(RSP)], &[0x48, 0x89, 0xE5]);
    check(P, Mn::Mov, &[r(EAX), r(ECX)], &[0x89, 0xC8]);
    check(R, Mn::Mov, &[r(AX), r(CX)], &[0x89, 0xC8]);
    check(R, Mn::Mov, &[r(EAX), r(ECX)], &[0x66, 0x89, 0xC8]);
}

#[test]
fn mov_immediate() {
    check(L, Mn::Mov, &[r(RAX), i(0x1234)], &[0x48, 0xC7, 0xC0, 0x34, 0x12, 0x00, 0x00]);
    check(L, Mn::Mov, &[r(RAX), i(-1)], &[0x48, 0xC7, 0xC0, 0xFF, 0xFF, 0xFF, 0xFF]);
    check(L, Mn::Mov, &[r(RAX), i(0xFFFF_FFFF)], &[0xB8, 0xFF, 0xFF, 0xFF, 0xFF]);
    check(
        L,
        Mn::Mov,
        &[r(RAX), i(0x1_2345_6789)],
        &[0x48, 0xB8, 0x89, 0x67, 0x45, 0x23, 0x01, 0x00, 0x00, 0x00],
    );
    check(
        L,
        Mn::Mov,
        &[r(RAX), Operand::imm_full(0x1234)],
        &[0x48, 0xB8, 0x34, 0x12, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
    );
    check(L, Mn::Mov, &[r(EAX), i(0x1234_5678)], &[0xB8, 0x78, 0x56, 0x34, 0x12]);
    check(L, Mn::Mov, &[r(R8), i(1)], &[0x49, 0xC7, 0xC0, 0x01, 0x00, 0x00, 0x00]);
    check(L, Mn::Mov, &[r(R8D), i(1)], &[0x41, 0xB8, 0x01, 0x00, 0x00, 0x00]);
    check(L, Mn::Mov, &[r(AL), i(5)], &[0xB0, 0x05]);
    check(L, Mn::Mov, &[r(AX), i(5)], &[0x66, 0xB8, 0x05, 0x00]);
    check(L, Mn::Mov, &[r(SIL), i(1)], &[0x40, 0xB6, 0x01]);
    check(L, Mn::Mov, &[r(AH), i(1)], &[0xB4, 0x01]);
    check(L, Mn::Mov, &[r(RSP), i(0x7C00)], &[0x48, 0xC7, 0xC4, 0x00, 0x7C, 0x00, 0x00]);
    check(L, Mn::Mov, &[r(RDI), i(0x9000)], &[0x48, 0xC7, 0xC7, 0x00, 0x90, 0x00, 0x00]);
    check(R, Mn::Mov, &[r(SP), i(0x7C00)], &[0xBC, 0x00, 0x7C]);
    check(R, Mn::Mov, &[r(AH), i(0x0E)], &[0xB4, 0x0E]);
    check(R, Mn::Mov, &[r(EAX), i(0x1000)], &[0x66, 0xB8, 0x00, 0x10, 0x00, 0x00]);
    check(R, Mn::Mov, &[r(EDX), i(0x534D_4150)], &[0x66, 0xBA, 0x50, 0x41, 0x4D, 0x53]);
    check(P, Mn::Mov, &[r(ECX), i(0xC000_0080)], &[0xB9, 0x80, 0x00, 0x00, 0xC0]);
    check(P, Mn::Mov, &[r(AX), i(0x10)], &[0x66, 0xB8, 0x10, 0x00]);
}

#[test]
fn mov_memory() {
    check(L, Mn::Mov, &[r(RAX), m(Mem::at_disp(RBP, -8))], &[0x48, 0x8B, 0x45, 0xF8]);
    check(L, Mn::Mov, &[r(RAX), m(Mem::at_disp(RBP, 16))], &[0x48, 0x8B, 0x45, 0x10]);
    check(L, Mn::Mov, &[r(RAX), m(Mem::at_disp(RBP, 0x100))], &[0x48, 0x8B, 0x85, 0x00, 0x01, 0x00, 0x00]);
    check(L, Mn::Mov, &[m(Mem::at_disp(RBP, -8)), r(RAX)], &[0x48, 0x89, 0x45, 0xF8]);
    check(L, Mn::Mov, &[r(RAX), m(Mem::at(RSP))], &[0x48, 0x8B, 0x04, 0x24]);
    check(L, Mn::Mov, &[r(RAX), m(Mem::at_disp(RSP, 8))], &[0x48, 0x8B, 0x44, 0x24, 0x08]);
    check(L, Mn::Mov, &[r(RAX), m(Mem::at(R12))], &[0x49, 0x8B, 0x04, 0x24]);
    check(L, Mn::Mov, &[r(RAX), m(Mem::at(R13))], &[0x49, 0x8B, 0x45, 0x00]);
    check(L, Mn::Mov, &[r(RAX), m(Mem::at(RBP))], &[0x48, 0x8B, 0x45, 0x00]);
    check(L, Mn::Mov, &[r(RAX), m(Mem::rip(0x10))], &[0x48, 0x8B, 0x05, 0x10, 0x00, 0x00, 0x00]);
    check(L, Mn::Mov, &[m(Mem::rip(0)), r(RAX)], &[0x48, 0x89, 0x05, 0x00, 0x00, 0x00, 0x00]);
    check(L, Mn::Mov, &[r(RAX), m(Mem::at(RAX))], &[0x48, 0x8B, 0x00]);
    check(L, Mn::Mov, &[r(RCX), m(Mem::at_disp(RAX, 8))], &[0x48, 0x8B, 0x48, 0x08]);
    check(L, Mn::Mov, &[m(Mem::at(RAX)), r(CL)], &[0x88, 0x08]);
    check(L, Mn::Mov, &[m(Mem::at(RAX)), r(CX)], &[0x66, 0x89, 0x08]);
    check(L, Mn::Mov, &[m(Mem::at(RAX)), r(ECX)], &[0x89, 0x08]);
    check(L, Mn::Mov, &[r(AL), m(Mem::at_disp(RBP, -1))], &[0x8A, 0x45, 0xFF]);
    check(L, Mn::Mov, &[m(Mem::at_disp(RBP, -1)), r(AL)], &[0x88, 0x45, 0xFF]);
    check(L, Mn::Mov, &[m(Mem::at_disp(RBP, -2)), r(AX)], &[0x66, 0x89, 0x45, 0xFE]);
    check(L, Mn::Mov, &[m(Mem::at_disp(RBP, -4)), r(EAX)], &[0x89, 0x45, 0xFC]);
    check(L, Mn::Mov, &[m(Mem::at(RAX).sized(Width::B8)), i(7)], &[0xC6, 0x00, 0x07]);
    check(L, Mn::Mov, &[m(Mem::at(RAX).sized(Width::B16)), i(7)], &[0x66, 0xC7, 0x00, 0x07, 0x00]);
    check(L, Mn::Mov, &[m(Mem::at(RAX).sized(Width::B32)), i(7)], &[0xC7, 0x00, 0x07, 0x00, 0x00, 0x00]);
    check(L, Mn::Mov, &[m(Mem::at(RAX).sized(Width::B64)), i(7)], &[0x48, 0xC7, 0x00, 0x07, 0x00, 0x00, 0x00]);
    check(L, Mn::Mov, &[r(RAX), m(Mem::at(RBX).index(RCX, 8))], &[0x48, 0x8B, 0x04, 0xCB]);
    check(L, Mn::Mov, &[r(RAX), m(Mem::at_disp(RBP, 8).index(RCX, 8))], &[0x48, 0x8B, 0x44, 0xCD, 0x08]);
    check(L, Mn::Mov, &[r(RAX), m(Mem::abs(0x9000))], &[0x48, 0x8B, 0x04, 0x25, 0x00, 0x90, 0x00, 0x00]);
    check(P, Mn::Mov, &[r(EAX), m(Mem::abs(0x9000))], &[0x8B, 0x05, 0x00, 0x90, 0x00, 0x00]);
    check(L, Mn::Mov, &[r(RAX), m(Mem::at_disp(RAX, 4).full())], &[0x48, 0x8B, 0x80, 0x04, 0x00, 0x00, 0x00]);
}

#[test]
fn mov_memory_real_mode() {
    check(R, Mn::Mov, &[r(AX), m(Mem::at_disp(BP, -2))], &[0x8B, 0x46, 0xFE]);
    check(R, Mn::Mov, &[r(AX), m(Mem::at(BP))], &[0x8B, 0x46, 0x00]);
    check(R, Mn::Mov, &[r(AX), m(Mem::abs(0x1234))], &[0x8B, 0x06, 0x34, 0x12]);
    check(R, Mn::Mov, &[r(AL), m(Mem::at(SI))], &[0x8A, 0x04]);
    check(R, Mn::Mov, &[m(Mem::at(SI)), r(AL)], &[0x88, 0x04]);
    check(R, Mn::Mov, &[m(Mem::at(BX)), r(AX)], &[0x89, 0x07]);
    check(R, Mn::Mov, &[m(Mem::at_disp(DI, 4)), r(EAX)], &[0x66, 0x89, 0x45, 0x04]);
    check(R, Mn::Mov, &[r(EAX), m(Mem::at_disp(DI, 0x28))], &[0x66, 0x8B, 0x45, 0x28]);
    check(R, Mn::Mov, &[r(CX), m(Mem::at(BP).index(SI, 1))], &[0x8B, 0x0A]);
    check(R, Mn::Mov, &[r(EAX), m(Mem::abs(0x7DF8))], &[0x66, 0x8B, 0x06, 0xF8, 0x7D]);
    check(R, Mn::Mov, &[m(Mem::abs(0x7C00).sized(Width::B8)), i(1)], &[0xC6, 0x06, 0x00, 0x7C, 0x01]);
    check(R, Mn::Mov, &[r(AX), m(Mem::at_disp(BX, 2).full())], &[0x8B, 0x87, 0x02, 0x00]);
}

#[test]
fn mov_segment_and_control() {
    check(R, Mn::Mov, &[Operand::SReg(SReg::Ds), r(AX)], &[0x8E, 0xD8]);
    check(R, Mn::Mov, &[Operand::SReg(SReg::Es), r(AX)], &[0x8E, 0xC0]);
    check(R, Mn::Mov, &[Operand::SReg(SReg::Ss), r(AX)], &[0x8E, 0xD0]);
    check(R, Mn::Mov, &[r(AX), Operand::SReg(SReg::Ds)], &[0x8C, 0xD8]);
    check(P, Mn::Mov, &[Operand::SReg(SReg::Ds), r(AX)], &[0x8E, 0xD8]);
    check(L, Mn::Mov, &[Operand::Cr(3), r(RAX)], &[0x0F, 0x22, 0xD8]);
    check(L, Mn::Mov, &[r(RAX), Operand::Cr(3)], &[0x0F, 0x20, 0xD8]);
    check(R, Mn::Mov, &[r(EAX), Operand::Cr(0)], &[0x0F, 0x20, 0xC0]);
    check(R, Mn::Mov, &[Operand::Cr(0), r(EAX)], &[0x0F, 0x22, 0xC0]);
    check(P, Mn::Mov, &[Operand::Cr(4), r(EAX)], &[0x0F, 0x22, 0xE0]);
    check(P, Mn::Mov, &[Operand::Cr(3), r(EAX)], &[0x0F, 0x22, 0xD8]);
}

#[test]
fn extending_moves_and_lea() {
    check(L, Mn::Movzx, &[r(EAX), m(Mem::at(RAX).sized(Width::B8))], &[0x0F, 0xB6, 0x00]);
    check(L, Mn::Movzx, &[r(RAX), m(Mem::at(RAX).sized(Width::B8))], &[0x48, 0x0F, 0xB6, 0x00]);
    check(L, Mn::Movzx, &[r(EAX), m(Mem::at(RAX).sized(Width::B16))], &[0x0F, 0xB7, 0x00]);
    check(L, Mn::Movzx, &[r(EAX), r(AL)], &[0x0F, 0xB6, 0xC0]);
    check(L, Mn::Movzx, &[r(EAX), r(CL)], &[0x0F, 0xB6, 0xC1]);
    check(L, Mn::Movzx, &[r(EAX), r(SIL)], &[0x40, 0x0F, 0xB6, 0xC6]);
    check(L, Mn::Movsx, &[r(RAX), m(Mem::at(RAX).sized(Width::B8))], &[0x48, 0x0F, 0xBE, 0x00]);
    check(L, Mn::Movsx, &[r(RAX), m(Mem::at(RAX).sized(Width::B16))], &[0x48, 0x0F, 0xBF, 0x00]);
    check(L, Mn::Movsxd, &[r(RAX), m(Mem::at(RAX).sized(Width::B32))], &[0x48, 0x63, 0x00]);
    check(L, Mn::Lea, &[r(RAX), m(Mem::at_disp(RBP, -16))], &[0x48, 0x8D, 0x45, 0xF0]);
    check(L, Mn::Lea, &[r(RAX), m(Mem::rip(0))], &[0x48, 0x8D, 0x05, 0x00, 0x00, 0x00, 0x00]);
    check(L, Mn::Lea, &[r(EAX), m(Mem::at_disp(RBP, -16))], &[0x8D, 0x45, 0xF0]);
    check(L, Mn::Xchg, &[r(RAX), r(RCX)], &[0x48, 0x87, 0xC8]);
    check(L, Mn::Bswap, &[r(EAX)], &[0x0F, 0xC8]);
    check(L, Mn::Bswap, &[r(RAX)], &[0x48, 0x0F, 0xC8]);
}

#[test]
fn push_and_pop() {
    check(L, Mn::Push, &[r(RAX)], &[0x50]);
    check(L, Mn::Push, &[r(RBP)], &[0x55]);
    check(L, Mn::Push, &[r(R12)], &[0x41, 0x54]);
    check(L, Mn::Pop, &[r(RBP)], &[0x5D]);
    check(L, Mn::Pop, &[r(RCX)], &[0x59]);
    check(L, Mn::Pop, &[r(R8)], &[0x41, 0x58]);
    check(L, Mn::Push, &[i(5)], &[0x6A, 0x05]);
    check(L, Mn::Push, &[i(0x100)], &[0x68, 0x00, 0x01, 0x00, 0x00]);
    check(L, Mn::Push, &[m(Mem::at_disp(RBP, -8).sized(Width::B64))], &[0xFF, 0x75, 0xF8]);
    check(L, Mn::Pop, &[m(Mem::at_disp(RBP, -8).sized(Width::B64))], &[0x8F, 0x45, 0xF8]);
    check(R, Mn::Push, &[r(AX)], &[0x50]);
    check(R, Mn::Push, &[i(0x100)], &[0x68, 0x00, 0x01]);
    check(R, Mn::Pop, &[r(BX)], &[0x5B]);
    check(P, Mn::Push, &[r(EAX)], &[0x50]);
}

#[test]
fn arithmetic() {
    check(L, Mn::Add, &[r(RAX), r(RCX)], &[0x48, 0x01, 0xC8]);
    check(L, Mn::Sub, &[r(RAX), r(RCX)], &[0x48, 0x29, 0xC8]);
    check(L, Mn::And, &[r(RAX), r(RCX)], &[0x48, 0x21, 0xC8]);
    check(L, Mn::Or, &[r(RAX), r(RCX)], &[0x48, 0x09, 0xC8]);
    check(L, Mn::Xor, &[r(RAX), r(RCX)], &[0x48, 0x31, 0xC8]);
    check(L, Mn::Cmp, &[r(RAX), r(RCX)], &[0x48, 0x39, 0xC8]);
    check(L, Mn::Xor, &[r(EAX), r(EAX)], &[0x31, 0xC0]);
    check(L, Mn::Add, &[r(RAX), i(8)], &[0x48, 0x83, 0xC0, 0x08]);
    check(L, Mn::Add, &[r(RAX), i(-1)], &[0x48, 0x83, 0xC0, 0xFF]);
    check(L, Mn::Sub, &[r(RSP), i(0x100)], &[0x48, 0x81, 0xEC, 0x00, 0x01, 0x00, 0x00]);
    check(L, Mn::Add, &[r(RSP), i(8)], &[0x48, 0x83, 0xC4, 0x08]);
    check(L, Mn::Sub, &[r(RAX), i(1)], &[0x48, 0x83, 0xE8, 0x01]);
    check(L, Mn::And, &[r(RAX), i(0xFF)], &[0x48, 0x81, 0xE0, 0xFF, 0x00, 0x00, 0x00]);
    check(L, Mn::Cmp, &[r(RAX), i(0)], &[0x48, 0x83, 0xF8, 0x00]);
    check(L, Mn::And, &[r(AL), i(0x20)], &[0x80, 0xE0, 0x20]);
    check(L, Mn::Cmp, &[r(AL), i(0)], &[0x80, 0xF8, 0x00]);
    check(L, Mn::Add, &[r(RAX), m(Mem::at_disp(RBP, -8))], &[0x48, 0x03, 0x45, 0xF8]);
    check(L, Mn::Add, &[m(Mem::at_disp(RBP, -8)), r(RAX)], &[0x48, 0x01, 0x45, 0xF8]);
    check(L, Mn::Add, &[m(Mem::at_disp(RBP, -8).sized(Width::B64)), i(1)], &[0x48, 0x83, 0x45, 0xF8, 0x01]);
    check(L, Mn::Cmp, &[m(Mem::at(RAX).sized(Width::B8)), i(0)], &[0x80, 0x38, 0x00]);
    check(L, Mn::Add, &[r(RAX), Operand::imm_full(8)], &[0x48, 0x81, 0xC0, 0x08, 0x00, 0x00, 0x00]);
    check(R, Mn::Or, &[r(AL), r(AL)], &[0x08, 0xC0]);
    check(R, Mn::Or, &[r(EAX), i(1)], &[0x66, 0x83, 0xC8, 0x01]);
    check(R, Mn::Add, &[r(DI), i(24)], &[0x83, 0xC7, 0x18]);
    check(R, Mn::Cmp, &[r(AX), i(0x4F)], &[0x83, 0xF8, 0x4F]);
    check(P, Mn::Or, &[r(EAX), i(0x8000_0001)], &[0x81, 0xC8, 0x01, 0x00, 0x00, 0x80]);
    check(P, Mn::Or, &[r(EAX), i(0x100)], &[0x81, 0xC8, 0x00, 0x01, 0x00, 0x00]);
}

#[test]
fn test_unary_and_multiply() {
    check(L, Mn::Test, &[r(RAX), r(RAX)], &[0x48, 0x85, 0xC0]);
    check(L, Mn::Test, &[r(AL), r(AL)], &[0x84, 0xC0]);
    check(L, Mn::Test, &[r(AL), i(0x20)], &[0xF6, 0xC0, 0x20]);
    check(R, Mn::Test, &[r(EBX), r(EBX)], &[0x66, 0x85, 0xDB]);
    check(L, Mn::Inc, &[r(RAX)], &[0x48, 0xFF, 0xC0]);
    check(L, Mn::Dec, &[r(RCX)], &[0x48, 0xFF, 0xC9]);
    check(L, Mn::Inc, &[m(Mem::at(RAX).sized(Width::B32))], &[0xFF, 0x00]);
    check(R, Mn::Inc, &[r(BP)], &[0xFF, 0xC5]);
    check(L, Mn::Neg, &[r(RAX)], &[0x48, 0xF7, 0xD8]);
    check(L, Mn::Not, &[r(RAX)], &[0x48, 0xF7, 0xD0]);
    check(L, Mn::Mul, &[r(RCX)], &[0x48, 0xF7, 0xE1]);
    check(L, Mn::Imul, &[r(RCX)], &[0x48, 0xF7, 0xE9]);
    check(L, Mn::Div, &[r(RCX)], &[0x48, 0xF7, 0xF1]);
    check(L, Mn::Idiv, &[r(RCX)], &[0x48, 0xF7, 0xF9]);
    check(L, Mn::Imul, &[r(RAX), r(RCX)], &[0x48, 0x0F, 0xAF, 0xC1]);
    check(L, Mn::Imul, &[r(RAX), r(RCX), i(8)], &[0x48, 0x6B, 0xC1, 0x08]);
    check(L, Mn::Imul, &[r(RAX), r(RAX), i(1000)], &[0x48, 0x69, 0xC0, 0xE8, 0x03, 0x00, 0x00]);
    check(L, Mn::Cqo, &[], &[0x48, 0x99]);
    check(L, Mn::Cdq, &[], &[0x99]);
    check(L, Mn::Cwd, &[], &[0x66, 0x99]);
    check(R, Mn::Cwd, &[], &[0x99]);
}

#[test]
fn shifts() {
    check(L, Mn::Shl, &[r(RAX), r(CL)], &[0x48, 0xD3, 0xE0]);
    check(L, Mn::Shr, &[r(RAX), r(CL)], &[0x48, 0xD3, 0xE8]);
    check(L, Mn::Sar, &[r(RAX), r(CL)], &[0x48, 0xD3, 0xF8]);
    check(L, Mn::Shl, &[r(RAX), i(3)], &[0x48, 0xC1, 0xE0, 0x03]);
    check(L, Mn::Shr, &[r(EAX), i(1)], &[0xC1, 0xE8, 0x01]);
    check(L, Mn::Shl, &[m(Mem::at_disp(RBP, -8).sized(Width::B64)), i(1)], &[0x48, 0xC1, 0x65, 0xF8, 0x01]);
    check(L, Mn::Shl, &[r(AL), i(4)], &[0xC0, 0xE0, 0x04]);
}

#[test]
fn control_flow() {
    check(L, Mn::Jmp, &[Operand::Rel(0)], &[0xE9, 0xFB, 0xFF, 0xFF, 0xFF]);
    check(L, Mn::Jmp, &[Operand::Rel(5)], &[0xE9, 0x00, 0x00, 0x00, 0x00]);
    check(L, Mn::Jmp, &[Operand::Rel(0x105)], &[0xE9, 0x00, 0x01, 0x00, 0x00]);
    check(L, Mn::Jcc(Cc::E), &[Operand::Rel(6)], &[0x0F, 0x84, 0x00, 0x00, 0x00, 0x00]);
    check(L, Mn::Jcc(Cc::Ne), &[Operand::Rel(0)], &[0x0F, 0x85, 0xFA, 0xFF, 0xFF, 0xFF]);
    check(L, Mn::Call, &[Operand::Rel(5)], &[0xE8, 0x00, 0x00, 0x00, 0x00]);
    check(L, Mn::Call, &[r(RAX)], &[0xFF, 0xD0]);
    check(L, Mn::Jmp, &[r(RAX)], &[0xFF, 0xE0]);
    check(L, Mn::Call, &[m(Mem::rip(0))], &[0xFF, 0x15, 0x00, 0x00, 0x00, 0x00]);
    check(L, Mn::Jmp, &[m(Mem::rip(0))], &[0xFF, 0x25, 0x00, 0x00, 0x00, 0x00]);
    check(L, Mn::Call, &[r(R11)], &[0x41, 0xFF, 0xD3]);
    check(L, Mn::Call, &[m(Mem::at_disp(R15, 0x140).sized(Width::B64))], &[0x41, 0xFF, 0x97, 0x40, 0x01, 0x00, 0x00]);
    check(L, Mn::Call, &[m(Mem::at_disp(RCX, 8))], &[0xFF, 0x51, 0x08]);
    check(L, Mn::Ret, &[], &[0xC3]);
    check(L, Mn::Ret, &[i(8)], &[0xC2, 0x08, 0x00]);
    check(R, Mn::Jmp, &[Operand::Rel(0)], &[0xE9, 0xFD, 0xFF]);
    check(R, Mn::Jcc(Cc::E), &[Operand::Rel(4)], &[0x0F, 0x84, 0x00, 0x00]);
    check(R, Mn::Jcc(Cc::B), &[Operand::Rel(0x14)], &[0x0F, 0x82, 0x10, 0x00]);
    check(R, Mn::Call, &[Operand::Rel(3)], &[0xE8, 0x00, 0x00]);
    check(R, Mn::JmpFar, &[Operand::Far { seg: 8, off: 0x1234, wide: false }], &[0xEA, 0x34, 0x12, 0x08, 0x00]);
    check(
        R,
        Mn::JmpFar,
        &[Operand::Far { seg: 8, off: 0x1234_5678, wide: true }],
        &[0x66, 0xEA, 0x78, 0x56, 0x34, 0x12, 0x08, 0x00],
    );
    check(P, Mn::JmpFar, &[Operand::Far { seg: 8, off: 0x1234, wide: true }], &[0xEA, 0x34, 0x12, 0x00, 0x00, 0x08, 0x00]);
    check(L, Mn::Setcc(Cc::E), &[r(AL)], &[0x0F, 0x94, 0xC0]);
    check(L, Mn::Setcc(Cc::Ne), &[r(CL)], &[0x0F, 0x95, 0xC1]);
    check(L, Mn::Setcc(Cc::L), &[r(AL)], &[0x0F, 0x9C, 0xC0]);
    check(L, Mn::Setcc(Cc::B), &[r(AL)], &[0x0F, 0x92, 0xC0]);
    check(L, Mn::Int, &[i(0x13)], &[0xCD, 0x13]);
    check(R, Mn::Int, &[i(0x10)], &[0xCD, 0x10]);
    check(L, Mn::Int3, &[], &[0xCC]);
    check(L, Mn::Iret, &[], &[0x48, 0xCF]);
    check(R, Mn::Iret, &[], &[0xCF]);
    check(L, Mn::Retf, &[], &[0x48, 0xCB]);
    check(R, Mn::Retf, &[], &[0xCB]);
}

#[test]
fn port_io_and_system() {
    check(L, Mn::In, &[r(AL), r(DX)], &[0xEC]);
    check(L, Mn::In, &[r(AX), r(DX)], &[0x66, 0xED]);
    check(L, Mn::In, &[r(EAX), r(DX)], &[0xED]);
    check(L, Mn::Out, &[r(DX), r(AL)], &[0xEE]);
    check(L, Mn::Out, &[r(DX), r(AX)], &[0x66, 0xEF]);
    check(L, Mn::Out, &[r(DX), r(EAX)], &[0xEF]);
    check(L, Mn::In, &[r(AL), i(0x60)], &[0xE4, 0x60]);
    check(L, Mn::Out, &[i(0x92), r(AL)], &[0xE6, 0x92]);
    check(R, Mn::In, &[r(AL), i(0x92)], &[0xE4, 0x92]);
    check(R, Mn::In, &[r(AX), r(DX)], &[0xED]);
    check(R, Mn::In, &[r(EAX), r(DX)], &[0x66, 0xED]);
    check(L, Mn::Hlt, &[], &[0xF4]);
    check(L, Mn::Cli, &[], &[0xFA]);
    check(L, Mn::Sti, &[], &[0xFB]);
    check(L, Mn::Cld, &[], &[0xFC]);
    check(L, Mn::Pause, &[], &[0xF3, 0x90]);
    check(L, Mn::Nop, &[], &[0x90]);
    check(L, Mn::Cpuid, &[], &[0x0F, 0xA2]);
    check(L, Mn::Rdtsc, &[], &[0x0F, 0x31]);
    check(L, Mn::Rdmsr, &[], &[0x0F, 0x32]);
    check(L, Mn::Wrmsr, &[], &[0x0F, 0x30]);
    check(L, Mn::Lgdt, &[m(Mem::rip(0))], &[0x0F, 0x01, 0x15, 0x00, 0x00, 0x00, 0x00]);
    check(L, Mn::Lidt, &[m(Mem::rip(0))], &[0x0F, 0x01, 0x1D, 0x00, 0x00, 0x00, 0x00]);
    check(L, Mn::Lidt, &[m(Mem::at(RAX))], &[0x0F, 0x01, 0x18]);
    check(L, Mn::Invlpg, &[m(Mem::at(RAX))], &[0x0F, 0x01, 0x38]);
    check(R, Mn::Lgdt, &[m(Mem::abs(0x1234).sized(Width::B32))], &[0x66, 0x0F, 0x01, 0x16, 0x34, 0x12]);
    check(R, Mn::Lgdt, &[m(Mem::abs(0x1234))], &[0x0F, 0x01, 0x16, 0x34, 0x12]);
    check(L, Mn::RepMovsb, &[], &[0xF3, 0xA4]);
    check(L, Mn::RepStosb, &[], &[0xF3, 0xAA]);
    check(L, Mn::RepMovsq, &[], &[0xF3, 0x48, 0xA5]);
    check(L, Mn::RepStosq, &[], &[0xF3, 0x48, 0xAB]);
    check(R, Mn::RepMovsb, &[], &[0xF3, 0xA4]);
    check(R, Mn::Lodsb, &[], &[0xAC]);
    check(R, Mn::Stosb, &[], &[0xAA]);
    check(L, Mn::Movsb, &[], &[0xA4]);
}

#[test]
fn atomics() {
    check(L, Mn::Cmpxchg, &[m(Mem::at(RDI)), r(RCX)], &[0x48, 0x0F, 0xB1, 0x0F]);
    check(L, Mn::Cmpxchg, &[m(Mem::at(RDI)), r(ECX)], &[0x0F, 0xB1, 0x0F]);
    check(L, Mn::Cmpxchg, &[m(Mem::at(RDI)), r(AX)], &[0x66, 0x0F, 0xB1, 0x07]);
    check(L, Mn::Cmpxchg, &[m(Mem::at(RDI)), r(CL)], &[0x0F, 0xB0, 0x0F]);
    check(L, Mn::Cmpxchg, &[r(RBX), r(RCX)], &[0x48, 0x0F, 0xB1, 0xCB]);
    check(L, Mn::Cmpxchg, &[m(Mem::at_disp(R8, 8)), r(R9)], &[0x4D, 0x0F, 0xB1, 0x48, 0x08]);
    check(L, Mn::Xadd, &[m(Mem::at(RDI)), r(RAX)], &[0x48, 0x0F, 0xC1, 0x07]);
    check(L, Mn::Xadd, &[m(Mem::at(RDI)), r(AL)], &[0x0F, 0xC0, 0x07]);
    check(L, Mn::Xadd, &[m(Mem::at(RSI)), r(SIL)], &[0x40, 0x0F, 0xC0, 0x36]);
    check(L, Mn::Xchg, &[m(Mem::at(RDI)), r(RAX)], &[0x48, 0x87, 0x07]);
    check(L, Mn::Xchg, &[r(RAX), m(Mem::at(RDI))], &[0x48, 0x87, 0x07]);
    check(L, Mn::Xchg, &[m(Mem::at(RDI).sized(Width::B8)), r(CL)], &[0x86, 0x0F]);
    check(L, Mn::Xchg, &[r(R8), m(Mem::at(RSP))], &[0x4C, 0x87, 0x04, 0x24]);
    check(L, Mn::Mfence, &[], &[0x0F, 0xAE, 0xF0]);
    check(L, Mn::LockCmpxchg, &[m(Mem::at(RDI)), r(RCX)], &[0xF0, 0x48, 0x0F, 0xB1, 0x0F]);
    check(L, Mn::LockXadd, &[m(Mem::at(RDI)), r(EAX)], &[0xF0, 0x0F, 0xC1, 0x07]);
    check(L, Mn::LockAdd, &[m(Mem::at(RDI).sized(Width::B64)), i(1)], &[0xF0, 0x48, 0x83, 0x07, 0x01]);
    check(L, Mn::LockAdd, &[m(Mem::at(RDI)), r(RAX)], &[0xF0, 0x48, 0x01, 0x07]);
    check(L, Mn::LockAdd, &[m(Mem::at(RDI).sized(Width::B16)), i(1)], &[0xF0, 0x66, 0x83, 0x07, 0x01]);
    check(L, Mn::LockSub, &[m(Mem::at(RDI).sized(Width::B32)), i(1)], &[0xF0, 0x83, 0x2F, 0x01]);
    check(L, Mn::LockAnd, &[m(Mem::at(RDI)), r(EAX)], &[0xF0, 0x21, 0x07]);
    check(L, Mn::LockOr, &[m(Mem::at(RDI).sized(Width::B8)), i(1)], &[0xF0, 0x80, 0x0F, 0x01]);
    check(L, Mn::LockXor, &[m(Mem::at(RDI)), r(RCX)], &[0xF0, 0x48, 0x31, 0x0F]);
    check(L, Mn::LockInc, &[m(Mem::at(RDI).sized(Width::B64))], &[0xF0, 0x48, 0xFF, 0x07]);
    check(L, Mn::LockDec, &[m(Mem::at(RDI).sized(Width::B32))], &[0xF0, 0xFF, 0x0F]);
    check(L, Mn::LockNot, &[m(Mem::at(RDI).sized(Width::B64))], &[0xF0, 0x48, 0xF7, 0x17]);
    check(L, Mn::LockNeg, &[m(Mem::at(RDI).sized(Width::B64))], &[0xF0, 0x48, 0xF7, 0x1F]);
    check(P, Mn::Cmpxchg, &[m(Mem::at(EDI)), r(ECX)], &[0x0F, 0xB1, 0x0F]);
    check(P, Mn::LockXadd, &[m(Mem::at(EBX)), r(EAX)], &[0xF0, 0x0F, 0xC1, 0x03]);
    check(P, Mn::Mfence, &[], &[0x0F, 0xAE, 0xF0]);
    check(R, Mn::LockInc, &[m(Mem::at(BX).sized(Width::B16))], &[0xF0, 0xFF, 0x07]);
    check(R, Mn::Xchg, &[m(Mem::at(SI)), r(AX)], &[0x87, 0x04]);
    check(R, Mn::Cmpxchg, &[m(Mem::at(BX)), r(EAX)], &[0x66, 0x0F, 0xB1, 0x07]);
    let lock_err = |mn: Mn, ops: &[Operand]| {
        let mut out = Vec::new();
        encode(L, mn, ops, &mut out).unwrap_err()
    };
    assert!(lock_err(Mn::LockAdd, &[r(RAX), i(1)]).ends_with("lock needs a memory destination"));
    assert!(lock_err(Mn::LockInc, &[r(RAX)]).ends_with("lock needs a memory destination"));
    assert!(lock_err(Mn::LockCmpxchg, &[r(RBX), r(RCX)]).ends_with("lock needs a memory destination"));
    fails(L, Mn::Cmpxchg, &[r(RAX), m(Mem::at(RDI))]);
    fails(L, Mn::Xchg, &[m(Mem::at(RDI).sized(Width::B64)), r(EAX)]);
    fails(L, Mn::Xadd, &[m(Mem::at(RDI)), i(1)]);
    fails(L, Mn::Mfence, &[r(RAX)]);
}

#[test]
fn vmx() {
    check(L, Mn::Vmxon, &[m(Mem::at(RAX))], &[0xF3, 0x0F, 0xC7, 0x30]);
    check(L, Mn::Vmxon, &[m(Mem::at_disp(R8, 8))], &[0xF3, 0x41, 0x0F, 0xC7, 0x70, 0x08]);
    check(L, Mn::Vmptrld, &[m(Mem::at(RDI))], &[0x0F, 0xC7, 0x37]);
    check(L, Mn::Vmclear, &[m(Mem::at(RDI).sized(Width::B64))], &[0x66, 0x0F, 0xC7, 0x37]);
    check(L, Mn::Vmcall, &[], &[0x0F, 0x01, 0xC1]);
    check(L, Mn::Vmlaunch, &[], &[0x0F, 0x01, 0xC2]);
    check(L, Mn::Vmresume, &[], &[0x0F, 0x01, 0xC3]);
    check(L, Mn::Vmxoff, &[], &[0x0F, 0x01, 0xC4]);
    check(L, Mn::Vmread, &[r(RAX), r(RCX)], &[0x0F, 0x78, 0xC8]);
    check(L, Mn::Vmread, &[m(Mem::at(RDI)), r(RAX)], &[0x0F, 0x78, 0x07]);
    check(L, Mn::Vmread, &[r(R9), r(R10)], &[0x45, 0x0F, 0x78, 0xD1]);
    check(L, Mn::Vmwrite, &[r(RCX), r(RAX)], &[0x0F, 0x79, 0xC8]);
    check(L, Mn::Vmwrite, &[r(R10), r(RAX)], &[0x44, 0x0F, 0x79, 0xD0]);
    check(L, Mn::Invept, &[r(RAX), m(Mem::at(RDI))], &[0x66, 0x0F, 0x38, 0x80, 0x07]);
    fails(L, Mn::Vmread, &[r(EAX), r(ECX)]);
    fails(L, Mn::Vmwrite, &[r(RCX), r(EAX)]);
    fails(L, Mn::Vmxon, &[m(Mem::at(RAX).sized(Width::B32))]);
    fails(L, Mn::Vmxon, &[r(RAX)]);
    fails(P, Mn::Vmlaunch, &[]);
    fails(L, Mn::Invept, &[r(EAX), m(Mem::at(RDI))]);
}

#[test]
fn fxsave() {
    check(L, Mn::Fxsave, &[m(Mem::at(RAX))], &[0x0F, 0xAE, 0x00]);
    check(L, Mn::Fxrstor, &[m(Mem::at(RCX))], &[0x0F, 0xAE, 0x09]);
    check(L, Mn::Fxsave, &[m(Mem::at_disp(R8, 8))], &[0x41, 0x0F, 0xAE, 0x40, 0x08]);
    check(L, Mn::Fxrstor, &[m(Mem::at(RSP))], &[0x0F, 0xAE, 0x0C, 0x24]);
    fails(L, Mn::Fxsave, &[r(RAX)]);
    fails(L, Mn::Fxrstor, &[m(Mem::at(RAX).sized(Width::B64))]);
    fails(L, Mn::Fxsave, &[]);
}

fn x(n: u8) -> Operand {
    Operand::Xmm(n)
}

#[test]
fn sse_scalar() {
    check(L, Mn::Movq, &[x(0), r(RAX)], &[0x66, 0x48, 0x0F, 0x6E, 0xC0]);
    check(L, Mn::Movq, &[r(RAX), x(0)], &[0x66, 0x48, 0x0F, 0x7E, 0xC0]);
    check(L, Mn::Movq, &[x(1), r(RCX)], &[0x66, 0x48, 0x0F, 0x6E, 0xC9]);
    check(L, Mn::Movq, &[x(8), r(R9)], &[0x66, 0x4D, 0x0F, 0x6E, 0xC1]);
    check(L, Mn::Movd, &[x(0), r(EAX)], &[0x66, 0x0F, 0x6E, 0xC0]);
    check(L, Mn::Movd, &[r(EAX), x(0)], &[0x66, 0x0F, 0x7E, 0xC0]);
    check(L, Mn::Addsd, &[x(0), x(1)], &[0xF2, 0x0F, 0x58, 0xC1]);
    check(L, Mn::Subsd, &[x(0), x(1)], &[0xF2, 0x0F, 0x5C, 0xC1]);
    check(L, Mn::Mulsd, &[x(0), x(1)], &[0xF2, 0x0F, 0x59, 0xC1]);
    check(L, Mn::Divsd, &[x(0), x(1)], &[0xF2, 0x0F, 0x5E, 0xC1]);
    check(L, Mn::Sqrtsd, &[x(0), x(0)], &[0xF2, 0x0F, 0x51, 0xC0]);
    check(L, Mn::Addss, &[x(0), x(1)], &[0xF3, 0x0F, 0x58, 0xC1]);
    check(L, Mn::Subss, &[x(0), x(1)], &[0xF3, 0x0F, 0x5C, 0xC1]);
    check(L, Mn::Mulss, &[x(0), x(1)], &[0xF3, 0x0F, 0x59, 0xC1]);
    check(L, Mn::Divss, &[x(0), x(1)], &[0xF3, 0x0F, 0x5E, 0xC1]);
    check(L, Mn::Sqrtss, &[x(0), x(1)], &[0xF3, 0x0F, 0x51, 0xC1]);
    check(L, Mn::Addsd, &[x(9), x(10)], &[0xF2, 0x45, 0x0F, 0x58, 0xCA]);
    check(L, Mn::Addsd, &[x(0), m(Mem::at(RAX).sized(Width::B64))], &[0xF2, 0x0F, 0x58, 0x00]);
    check(L, Mn::Ucomisd, &[x(0), x(1)], &[0x66, 0x0F, 0x2E, 0xC1]);
    check(L, Mn::Ucomiss, &[x(1), x(0)], &[0x0F, 0x2E, 0xC8]);
    check(L, Mn::Cvtsi2sd, &[x(0), r(RAX)], &[0xF2, 0x48, 0x0F, 0x2A, 0xC0]);
    check(L, Mn::Cvtsi2ss, &[x(0), r(RAX)], &[0xF3, 0x48, 0x0F, 0x2A, 0xC0]);
    check(L, Mn::Cvtsi2sd, &[x(0), r(EAX)], &[0xF2, 0x0F, 0x2A, 0xC0]);
    check(L, Mn::Cvttsd2si, &[r(RAX), x(0)], &[0xF2, 0x48, 0x0F, 0x2C, 0xC0]);
    check(L, Mn::Cvttss2si, &[r(RAX), x(0)], &[0xF3, 0x48, 0x0F, 0x2C, 0xC0]);
    check(L, Mn::Cvttsd2si, &[r(EAX), x(1)], &[0xF2, 0x0F, 0x2C, 0xC1]);
    check(L, Mn::Cvtss2sd, &[x(0), x(0)], &[0xF3, 0x0F, 0x5A, 0xC0]);
    check(L, Mn::Cvtsd2ss, &[x(0), x(0)], &[0xF2, 0x0F, 0x5A, 0xC0]);
    check(L, Mn::Ldmxcsr, &[m(Mem::at(RSP))], &[0x0F, 0xAE, 0x14, 0x24]);
    check(L, Mn::Stmxcsr, &[m(Mem::at(RSP))], &[0x0F, 0xAE, 0x1C, 0x24]);
    fails(L, Mn::Movq, &[x(0), r(EAX)]);
    fails(L, Mn::Movd, &[r(RAX), x(0)]);
    fails(L, Mn::Addsd, &[x(0), r(RAX)]);
    fails(P, Mn::Addsd, &[x(8), x(0)]);
    fails(L, Mn::Cvtsi2sd, &[x(0), r(AX)]);
    fails(L, Mn::Addsd, &[x(16), x(0)]);
    fails(L, Mn::Ldmxcsr, &[m(Mem::at(RSP).sized(Width::B64))]);
}

#[test]
fn field_positions() {
    let (_, info) = enc(L, Mn::Mov, &[r(RAX), m(Mem::rip(0x10))]);
    assert_eq!(info.disp, Some(Field { pos: 3, size: 4 }));
    let (_, info) = enc(L, Mn::Jmp, &[Operand::Rel(0)]);
    assert_eq!(info.rel, Some(Field { pos: 1, size: 4 }));
    let (_, info) = enc(L, Mn::Jcc(Cc::E), &[Operand::Rel(0)]);
    assert_eq!(info.rel, Some(Field { pos: 2, size: 4 }));
    let (_, info) = enc(L, Mn::Mov, &[r(RAX), i(5)]);
    assert_eq!(info.imm, Some(Field { pos: 3, size: 4 }));
    let (_, info) = enc(L, Mn::Mov, &[m(Mem::rip(0).sized(Width::B64)), i(5)]);
    assert_eq!(info.disp, Some(Field { pos: 3, size: 4 }));
    assert_eq!(info.imm, Some(Field { pos: 7, size: 4 }));
    assert_eq!(info.len, 11);
    let (_, info) = enc(R, Mn::Mov, &[r(SI), Operand::imm_full(0x7C10)]);
    assert_eq!(info.imm, Some(Field { pos: 1, size: 2 }));
}

#[test]
fn rejected_forms() {
    fails(R, Mn::Mov, &[r(RAX), r(RCX)]);
    fails(L, Mn::Mov, &[r(AH), r(SIL)]);
    fails(L, Mn::Mov, &[m(Mem::at(RAX)), i(5)]);
    fails(L, Mn::Mov, &[r(RAX), m(Mem::at(RBP).index(RSP, 1))]);
    fails(L, Mn::Mov, &[r(RAX), m(Mem::at(EAX))]);
    fails(L, Mn::JmpFar, &[Operand::Far { seg: 8, off: 0, wide: true }]);
    fails(R, Mn::Mov, &[r(AX), m(Mem::at(AX))]);
    fails(R, Mn::Mov, &[r(AX), m(Mem::rip(0))]);
    fails(P, Mn::Mov, &[r(EAX), m(Mem::rip(0))]);
    fails(L, Mn::Mov, &[r(RAX), r(EAX)]);
    fails(L, Mn::Add, &[r(RAX), i(0x1_0000_0000)]);
    fails(L, Mn::Mov, &[r(AL), i(300)]);
    fails(L, Mn::In, &[r(BL), r(DX)]);
    fails(L, Mn::Jmp, &[r(EAX)]);
    fails(L, Mn::Shl, &[r(RAX), r(AL)]);
    fails(L, Mn::Setcc(Cc::E), &[r(EAX)]);
    fails(L, Mn::Hlt, &[r(RAX)]);
}

#[test]
fn names_round_trip() {
    for name in ["rax", "eax", "ax", "al", "ah", "sil", "r8", "r8d", "r8w", "r8b", "r15", "rsp", "spl"] {
        let reg = Reg::from_name(name).unwrap();
        assert_eq!(reg.name(), name);
    }
    assert!(Reg::from_name("r16").is_none());
    assert!(Reg::from_name("rip").is_none());
    assert_eq!(Mn::from_name("jz"), Some(Mn::Jcc(Cc::E)));
    assert_eq!(Mn::from_name("jnc"), Some(Mn::Jcc(Cc::Ae)));
    assert_eq!(Mn::from_name("setne"), Some(Mn::Setcc(Cc::Ne)));
    assert_eq!(Mn::from_name("rep movsb"), Some(Mn::RepMovsb));
    assert_eq!(Mn::from_name("lock cmpxchg"), Some(Mn::LockCmpxchg));
    assert_eq!(Mn::from_name("lock mov"), None);
    assert_eq!(Mn::LockXadd.name(), "lock xadd");
    assert_eq!(Mn::from_name("iretq"), Some(Mn::Iret));
    assert_eq!(Mn::Jcc(Cc::E).name(), "je");
    assert_eq!(text(Mn::Mov, &[r(RAX), m(Mem::at_disp(RBP, -8))]), "mov rax, [rbp-8]");
    assert_eq!(text(Mn::Mov, &[m(Mem::at(RAX).sized(Width::B8)), i(7)]), "mov byte [rax], 7");
    assert_eq!(text(Mn::Lea, &[r(RAX), m(Mem::rip(0x100))]), "lea rax, [rip+0x100]");
    assert_eq!(text(Mn::Mov, &[r(RAX), m(Mem::at(RBX).index(RCX, 8))]), "mov rax, [rbx+rcx*8]");
    assert_eq!(text(Mn::Jmp, &[Operand::Rel(0)]), "jmp $+0");
}
