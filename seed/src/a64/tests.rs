//! Encoder test vectors derived by hand from the encoding tables of the Arm Architecture Reference Manual; `canon` is checked against QEMU's decoder by scripts/a64-decode-test.ps1 and copied into kernel/tamxl/tests/a64_test.tmxl.

use super::*;

const UXTB: ExtendKind = ExtendKind::Uxtb;
const UXTW: ExtendKind = ExtendKind::Uxtw;
const UXTX: ExtendKind = ExtendKind::Uxtx;
const SXTW: ExtendKind = ExtendKind::Sxtw;
const SXTX: ExtendKind = ExtendKind::Sxtx;

fn x(n: u8) -> Operand {
    Operand::Reg(Reg::x(n))
}

fn w(n: u8) -> Operand {
    Operand::Reg(Reg::w(n))
}

fn sp() -> Operand {
    Operand::Reg(Reg::SP)
}

fn wsp() -> Operand {
    Operand::Reg(Reg::WSP)
}

fn xzr() -> Operand {
    Operand::Reg(Reg::XZR)
}

fn wzr() -> Operand {
    Operand::Reg(Reg::WZR)
}

fn s(n: u8) -> Operand {
    Operand::FReg(FReg::s(n))
}

fn d(n: u8) -> Operand {
    Operand::FReg(FReg::d(n))
}

fn q(n: u8) -> Operand {
    Operand::FReg(FReg::q(n))
}

fn i(v: i64) -> Operand {
    Operand::Imm(v)
}

fn lsl(a: u8) -> Operand {
    Operand::Shift(ShiftKind::Lsl, a)
}

fn asr(a: u8) -> Operand {
    Operand::Shift(ShiftKind::Asr, a)
}

fn ror(a: u8) -> Operand {
    Operand::Shift(ShiftKind::Ror, a)
}

fn amount(a: i32) -> Option<u8> {
    if a < 0 { None } else { Some(a as u8) }
}

fn ext(k: ExtendKind, a: i32) -> Operand {
    Operand::Extend(k, amount(a))
}

fn base_of(b: Operand) -> Reg {
    match b {
        Operand::Reg(r) => r,
        _ => panic!("a base is a register"),
    }
}

fn mo(b: Operand, off: i64) -> Operand {
    Operand::Mem(Mem::off(base_of(b), off))
}

fn mpre(b: Operand, off: i64) -> Operand {
    Operand::Mem(Mem::pre(base_of(b), off))
}

fn mpost(b: Operand, off: i64) -> Operand {
    Operand::Mem(Mem::post(base_of(b), off))
}

fn mr(b: Operand, idx: Operand, k: ExtendKind, a: i32) -> Operand {
    Operand::Mem(Mem::reg(base_of(b), base_of(idx), k, amount(a)))
}

fn rel(v: i64) -> Operand {
    Operand::Rel(v)
}

fn c(cond: Cond) -> Operand {
    Operand::Cond(cond)
}

fn sr(name: &str) -> Operand {
    Operand::SysReg(sysreg_lookup(name).unwrap_or_else(|| panic!("no system register {}", name)))
}

fn srx(op0: u16, op1: u16, crn: u16, crm: u16, op2: u16) -> Operand {
    Operand::SysReg(sysreg(op0, op1, crn, crm, op2))
}

fn ps(p: PState) -> Operand {
    Operand::PState(p)
}

fn bar(name: &str) -> Operand {
    Operand::Barrier(barrier_lookup(name).unwrap_or_else(|| panic!("no barrier {}", name)))
}

fn op(mn: Mn, name: &str) -> Operand {
    Operand::SysOp(sysop_lookup(mn, name).unwrap_or_else(|| panic!("no operation {}", name)))
}

fn v(mn: Mn, ops: &[Operand], word: u32) -> (Mn, Vec<Operand>, u32) {
    (mn, ops.to_vec(), word)
}

fn check(mn: Mn, ops: &[Operand], word: u32) {
    let mut out = Vec::new();
    let e = encode(mn, ops, &mut out).unwrap_or_else(|err| panic!("{}", err));
    assert_eq!(e.word, word, "{}: got {:08X}, expected {:08X}", text(mn, ops), e.word, word);
    assert_eq!(out, word.to_le_bytes(), "bytes of {}", text(mn, ops));
}

/// Expects the encoder to fail with a message that contains the text.
fn fails(mn: Mn, ops: &[Operand], msg: &str) {
    let mut out = Vec::new();
    match encode(mn, ops, &mut out) {
        Ok(e) => panic!("{} should fail, gave {:08X}", text(mn, ops), e.word),
        Err(err) => assert!(err.contains(msg), "{}: '{}' lacks '{}'", text(mn, ops), err, msg),
    }
    assert!(out.is_empty());
}

/// Instructions in the form QEMU's decoder prints them, one per line.
fn canon() -> Vec<(Mn, Vec<Operand>, u32)> {
    vec![
        v(Mn::Add, &[x(0), x(1), i(1)], 0x9100_0420),
        v(Mn::Add, &[w(0), w(1), i(4095)], 0x113F_FC20),
        v(Mn::Add, &[x(0), x(1), i(1), lsl(12)], 0x9140_0420),
        v(Mn::Add, &[sp(), sp(), i(16)], 0x9100_43FF),
        v(Mn::Sub, &[sp(), sp(), i(32)], 0xD100_83FF),
        v(Mn::Adds, &[x(0), x(1), i(1)], 0xB100_0420),
        v(Mn::Subs, &[w(2), w(3), i(7)], 0x7100_1C62),
        v(Mn::Cmp, &[x(0), i(42)], 0xF100_A81F),
        v(Mn::Cmn, &[w(1), i(1)], 0x3100_043F),
        v(Mn::Mov, &[x(29), sp()], 0x9100_03FD),
        v(Mn::Mov, &[sp(), x(1)], 0x9100_003F),
        v(Mn::Mov, &[x(0), i(0x1234)], 0xD282_4680),
        v(Mn::Movk, &[x(0), i(0xBEEF), lsl(16)], 0xF2B7_DDE0),
        v(Mn::Movk, &[w(1), i(0xFFFF)], 0x729F_FFE1),
        v(Mn::Mov, &[x(0), i(0x10000)], 0xD2A0_0020),
        v(Mn::Mov, &[x(0), i(-1)], 0x9280_0000),
        v(Mn::Mov, &[w(0), i(-2)], 0x1280_0020),
        v(Mn::Mov, &[x(2), i(-6)], 0x9280_00A2),
        v(Mn::Mov, &[x(0), i(0x5555_5555_5555_5555)], 0xB200_F3E0),
        v(Mn::Mov, &[x(1), i(0xFFFF_0000_FFFF_0000u64 as i64)], 0xB210_3FE1),
        v(Mn::And, &[x(0), x(1), i(0xFF)], 0x9240_1C20),
        v(Mn::And, &[w(0), w(1), i(0xFF)], 0x1200_1C20),
        v(Mn::Eor, &[x(3), x(4), i(0x8000_0000_0000_0000u64 as i64)], 0xD241_0083),
        v(Mn::Ands, &[w(5), w(6), i(0x0F0F_0F0F)], 0x7200_CCC5),
        v(Mn::Tst, &[x(0), i(7)], 0xF240_081F),
        v(Mn::Orr, &[w(0), w(0), i(0x8000_0000)], 0x3201_0000),
        v(Mn::Mov, &[x(0), x(1)], 0xAA01_03E0),
        v(Mn::Mov, &[w(0), w(1)], 0x2A01_03E0),
        v(Mn::And, &[x(0), x(1), x(2)], 0x8A02_0020),
        v(Mn::Orr, &[x(0), x(1), x(2), lsl(4)], 0xAA02_1020),
        v(Mn::Eor, &[w(3), w(4), w(5), ror(8)], 0x4AC5_2083),
        v(Mn::Bic, &[x(0), x(1), x(2)], 0x8A22_0020),
        v(Mn::Orn, &[x(0), x(1), x(2)], 0xAA22_0020),
        v(Mn::Eon, &[x(0), x(1), x(2)], 0xCA22_0020),
        v(Mn::Ands, &[x(0), x(1), x(2)], 0xEA02_0020),
        v(Mn::Bics, &[w(0), w(1), w(2)], 0x6A22_0020),
        v(Mn::Tst, &[x(1), x(2)], 0xEA02_003F),
        v(Mn::Mvn, &[x(0), x(1)], 0xAA21_03E0),
        v(Mn::Add, &[x(0), x(1), x(2)], 0x8B02_0020),
        v(Mn::Add, &[x(0), x(1), x(2), lsl(3)], 0x8B02_0C20),
        v(Mn::Sub, &[w(0), w(1), w(2), asr(31)], 0x4B82_7C20),
        v(Mn::Subs, &[x(0), x(1), x(2)], 0xEB02_0020),
        v(Mn::Adds, &[w(0), w(1), w(2)], 0x2B02_0020),
        v(Mn::Cmp, &[x(0), x(1)], 0xEB01_001F),
        v(Mn::Cmn, &[x(0), x(1)], 0xAB01_001F),
        v(Mn::Neg, &[x(0), x(1)], 0xCB01_03E0),
        v(Mn::Negs, &[w(0), w(1)], 0x6B01_03E0),
        v(Mn::Add, &[sp(), sp(), x(0)], 0x8B20_63FF),
        v(Mn::Add, &[x(0), x(1), w(2), ext(SXTW, -1)], 0x8B22_C020),
        v(Mn::Sub, &[x(0), sp(), x(2), lsl(3)], 0xCB22_6FE0),
        v(Mn::Add, &[x(0), x(1), w(2), ext(UXTW, 2)], 0x8B22_4820),
        v(Mn::Cmp, &[sp(), x(1)], 0xEB21_63FF),
        v(Mn::Lsl, &[x(0), x(1), i(3)], 0xD37D_F020),
        v(Mn::Lsr, &[x(0), x(1), i(3)], 0xD343_FC20),
        v(Mn::Asr, &[x(0), x(1), i(3)], 0x9343_FC20),
        v(Mn::Lsl, &[w(0), w(1), i(1)], 0x531F_7820),
        v(Mn::Lsr, &[w(2), w(3), i(31)], 0x531F_7C62),
        v(Mn::Asr, &[w(0), w(1), i(4)], 0x1304_7C20),
        v(Mn::Ror, &[x(0), x(1), i(8)], 0x93C1_2020),
        v(Mn::Lsl, &[x(0), x(1), x(2)], 0x9AC2_2020),
        v(Mn::Lsr, &[w(0), w(1), w(2)], 0x1AC2_2420),
        v(Mn::Asr, &[x(0), x(1), x(2)], 0x9AC2_2820),
        v(Mn::Ror, &[x(0), x(1), x(2)], 0x9AC2_2C20),
        v(Mn::Ubfx, &[x(0), x(1), i(4), i(8)], 0xD344_2C20),
        v(Mn::Sbfx, &[w(0), w(1), i(1), i(3)], 0x1301_0C20),
        v(Mn::Ubfiz, &[x(0), x(1), i(2), i(30)], 0xD37E_7420),
        v(Mn::Sbfiz, &[x(0), x(1), i(3), i(5)], 0x937D_1020),
        v(Mn::Uxtb, &[w(0), w(1)], 0x5300_1C20),
        v(Mn::Uxth, &[w(0), w(1)], 0x5300_3C20),
        v(Mn::Sxtb, &[x(0), w(1)], 0x9340_1C20),
        v(Mn::Sxth, &[w(0), w(1)], 0x1300_3C20),
        v(Mn::Sxtw, &[x(0), w(1)], 0x9340_7C20),
        v(Mn::Extr, &[x(0), x(1), x(2), i(12)], 0x93C2_3020),
        v(Mn::Adr, &[x(0), rel(0x10)], 0x1000_0080),
        v(Mn::Adr, &[x(1), rel(-4)], 0x10FF_FFE1),
        v(Mn::Adr, &[x(2), rel(3)], 0x7000_0002),
        v(Mn::Adrp, &[x(0), rel(0x1000)], 0xB000_0000),
        v(Mn::Adrp, &[x(3), rel(-0x2000)], 0xD0FF_FFE3),
        v(Mn::Mul, &[x(0), x(1), x(2)], 0x9B02_7C20),
        v(Mn::Mul, &[w(0), w(1), w(2)], 0x1B02_7C20),
        v(Mn::Madd, &[x(0), x(1), x(2), x(3)], 0x9B02_0C20),
        v(Mn::Msub, &[x(0), x(1), x(2), x(3)], 0x9B02_8C20),
        v(Mn::Smulh, &[x(0), x(1), x(2)], 0x9B42_7C20),
        v(Mn::Umulh, &[x(0), x(1), x(2)], 0x9BC2_7C20),
        v(Mn::Udiv, &[x(0), x(1), x(2)], 0x9AC2_0820),
        v(Mn::Sdiv, &[w(0), w(1), w(2)], 0x1AC2_0C20),
        v(Mn::Csel, &[x(0), x(1), x(2), c(Cond::EQ)], 0x9A82_0020),
        v(Mn::Csinc, &[w(0), w(1), w(2), c(Cond::NE)], 0x1A82_1420),
        v(Mn::Csinv, &[x(0), x(1), x(2), c(Cond::GE)], 0xDA82_A020),
        v(Mn::Csneg, &[x(0), x(1), x(2), c(Cond::LT)], 0xDA82_B420),
        v(Mn::Cset, &[x(0), c(Cond::EQ)], 0x9A9F_17E0),
        v(Mn::Csetm, &[w(1), c(Cond::HI)], 0x5A9F_93E1),
        v(Mn::Cinc, &[x(0), x(1), c(Cond::LO)], 0x9A81_2420),
        v(Mn::Cneg, &[x(0), x(1), c(Cond::MI)], 0xDA81_5420),
        v(Mn::Clz, &[x(0), x(1)], 0xDAC0_1020),
        v(Mn::Clz, &[w(0), w(1)], 0x5AC0_1020),
        v(Mn::Rbit, &[x(0), x(1)], 0xDAC0_0020),
        v(Mn::Rev, &[x(0), x(1)], 0xDAC0_0C20),
        v(Mn::Rev, &[w(0), w(1)], 0x5AC0_0820),
        v(Mn::Rev16, &[w(0), w(1)], 0x5AC0_0420),
        v(Mn::Rev32, &[x(0), x(1)], 0xDAC0_0820),
        v(Mn::Ldr, &[x(0), mo(x(1), 0)], 0xF940_0020),
        v(Mn::Ldr, &[x(0), mo(x(1), 8)], 0xF940_0420),
        v(Mn::Ldr, &[w(0), mo(sp(), 4)], 0xB940_07E0),
        v(Mn::Str, &[x(30), mo(sp(), 32760)], 0xF93F_FFFE),
        v(Mn::Ldrb, &[w(0), mo(x(1), 1)], 0x3940_0420),
        v(Mn::Strb, &[w(2), mo(x(3), 4095)], 0x393F_FC62),
        v(Mn::Ldrh, &[w(0), mo(x(1), 2)], 0x7940_0420),
        v(Mn::Strh, &[w(0), mo(x(1), 6)], 0x7900_0C20),
        v(Mn::Ldrsb, &[x(0), mo(x(1), 0)], 0x3980_0020),
        v(Mn::Ldrsb, &[w(0), mo(x(1), 0)], 0x39C0_0020),
        v(Mn::Ldrsh, &[x(0), mo(x(1), 4)], 0x7980_0820),
        v(Mn::Ldrsh, &[w(0), mo(x(1), 0)], 0x79C0_0020),
        v(Mn::Ldrsw, &[x(0), mo(x(1), 4)], 0xB980_0420),
        v(Mn::Ldur, &[x(0), mo(x(1), -8)], 0xF85F_8020),
        v(Mn::Ldur, &[w(0), mo(x(1), 3)], 0xB840_3020),
        v(Mn::Stur, &[x(0), mo(x(1), 255)], 0xF80F_F020),
        v(Mn::Sturb, &[w(0), mo(x(1), -1)], 0x381F_F020),
        v(Mn::Ldurh, &[w(0), mo(x(1), -2)], 0x785F_E020),
        v(Mn::Ldursw, &[x(0), mo(x(1), -4)], 0xB89F_C020),
        v(Mn::Ldursb, &[w(0), mo(x(1), -3)], 0x38DF_D020),
        v(Mn::Ldursh, &[x(0), mo(x(1), 1)], 0x7880_1020),
        v(Mn::Sturh, &[w(0), mo(x(1), 1)], 0x7800_1020),
        v(Mn::Ldurb, &[w(0), mo(x(1), -256)], 0x3850_0020),
        v(Mn::Str, &[x(0), mpre(sp(), -16)], 0xF81F_0FE0),
        v(Mn::Ldr, &[x(0), mpost(sp(), 16)], 0xF841_07E0),
        v(Mn::Ldrb, &[w(1), mpre(x(2), 1)], 0x3840_1C41),
        v(Mn::Strh, &[w(1), mpost(x(2), -2)], 0x781F_E441),
        v(Mn::Ldr, &[x(0), mr(x(1), x(2), UXTX, -1)], 0xF862_6820),
        v(Mn::Ldr, &[x(0), mr(x(1), x(2), UXTX, 3)], 0xF862_7820),
        v(Mn::Ldr, &[w(0), mr(x(1), w(2), UXTW, 2)], 0xB862_5820),
        v(Mn::Ldrb, &[w(0), mr(x(1), w(2), UXTW, -1)], 0x3862_4820),
        v(Mn::Strh, &[w(0), mr(x(1), x(2), UXTX, 1)], 0x7822_7820),
        v(Mn::Ldrsw, &[x(0), mr(x(1), w(2), SXTW, 2)], 0xB8A2_D820),
        v(Mn::Str, &[x(0), mr(x(1), x(2), SXTX, -1)], 0xF822_E820),
        v(Mn::Ldr, &[x(0), rel(0x100)], 0x5800_0800),
        v(Mn::Ldr, &[w(1), rel(-8)], 0x18FF_FFC1),
        v(Mn::Ldrsw, &[x(2), rel(4)], 0x9800_0022),
        v(Mn::Ldr, &[d(0), rel(8)], 0x5C00_0040),
        v(Mn::Ldr, &[d(0), mo(x(1), 8)], 0xFD40_0420),
        v(Mn::Str, &[s(1), mo(sp(), 4)], 0xBD00_07E1),
        v(Mn::Ldr, &[q(2), mo(x(3), 16)], 0x3DC0_0462),
        v(Mn::Str, &[q(0), mpre(sp(), -32)], 0x3C9E_0FE0),
        v(Mn::Ldur, &[d(1), mo(x(0), -8)], 0xFC5F_8001),
        v(Mn::Ldr, &[d(0), mr(x(1), x(2), UXTX, 3)], 0xFC62_7820),
        v(Mn::Stp, &[x(29), x(30), mpre(sp(), -16)], 0xA9BF_7BFD),
        v(Mn::Ldp, &[x(29), x(30), mpost(sp(), 16)], 0xA8C1_7BFD),
        v(Mn::Stp, &[x(0), x(1), mo(sp(), 16)], 0xA901_07E0),
        v(Mn::Ldp, &[w(0), w(1), mo(x(2), -8)], 0x297F_0440),
        v(Mn::Stp, &[d(8), d(9), mpre(sp(), -16)], 0x6DBF_27E8),
        v(Mn::Ldp, &[q(0), q(1), mpost(sp(), 32)], 0xACC1_07E0),
        v(Mn::Stp, &[q(0), q(1), mpre(sp(), -32)], 0xADBF_07E0),
        v(Mn::Ldp, &[s(0), s(1), mo(x(0), 0)], 0x2D40_0400),
        v(Mn::Ldxr, &[x(0), mo(x(1), 0)], 0xC85F_7C20),
        v(Mn::Ldaxr, &[x(0), mo(x(1), 0)], 0xC85F_FC20),
        v(Mn::Stxr, &[w(2), x(0), mo(x(1), 0)], 0xC802_7C20),
        v(Mn::Stlxr, &[w(2), x(0), mo(x(1), 0)], 0xC802_FC20),
        v(Mn::Ldxr, &[w(0), mo(x(1), 0)], 0x885F_7C20),
        v(Mn::Stxr, &[w(3), w(0), mo(sp(), 0)], 0x8803_7FE0),
        v(Mn::Ldaxr, &[w(0), mo(x(1), 0)], 0x885F_FC20),
        v(Mn::Stlxr, &[w(2), w(0), mo(x(1), 0)], 0x8802_FC20),
        v(Mn::Ldxrb, &[w(0), mo(x(1), 0)], 0x085F_7C20),
        v(Mn::Stxrb, &[w(2), w(0), mo(x(1), 0)], 0x0802_7C20),
        v(Mn::Ldaxrb, &[w(0), mo(x(1), 0)], 0x085F_FC20),
        v(Mn::Stlxrb, &[w(2), w(0), mo(x(1), 0)], 0x0802_FC20),
        v(Mn::Ldxrh, &[w(0), mo(x(1), 0)], 0x485F_7C20),
        v(Mn::Stxrh, &[w(2), w(0), mo(x(1), 0)], 0x4802_7C20),
        v(Mn::Ldaxrh, &[w(0), mo(x(1), 0)], 0x485F_FC20),
        v(Mn::Stlxrh, &[w(2), w(0), mo(x(1), 0)], 0x4802_FC20),
        v(Mn::Ldar, &[x(0), mo(x(1), 0)], 0xC8DF_FC20),
        v(Mn::Stlr, &[x(0), mo(x(1), 0)], 0xC89F_FC20),
        v(Mn::Ldar, &[w(0), mo(x(1), 0)], 0x88DF_FC20),
        v(Mn::Stlr, &[w(0), mo(x(1), 0)], 0x889F_FC20),
        v(Mn::Ldarb, &[w(0), mo(x(1), 0)], 0x08DF_FC20),
        v(Mn::Stlrb, &[w(0), mo(x(1), 0)], 0x089F_FC20),
        v(Mn::Ldarh, &[w(0), mo(x(1), 0)], 0x48DF_FC20),
        v(Mn::Stlrh, &[w(0), mo(x(1), 0)], 0x489F_FC20),
        v(Mn::Clrex, &[], 0xD503_3F5F),
        v(Mn::B, &[rel(8)], 0x1400_0002),
        v(Mn::B, &[rel(-4)], 0x17FF_FFFF),
        v(Mn::Bl, &[rel(0x1000)], 0x9400_0400),
        v(Mn::Bcond(Cond::EQ), &[rel(8)], 0x5400_0040),
        v(Mn::Bcond(Cond::NE), &[rel(-8)], 0x54FF_FFC1),
        v(Mn::Bcond(Cond::HS), &[rel(4)], 0x5400_0022),
        v(Mn::Bcond(Cond::LT), &[rel(0x100)], 0x5400_080B),
        v(Mn::Cbz, &[x(0), rel(8)], 0xB400_0040),
        v(Mn::Cbnz, &[w(1), rel(-4)], 0x35FF_FFE1),
        v(Mn::Tbz, &[w(0), i(3), rel(8)], 0x3618_0040),
        v(Mn::Tbnz, &[x(1), i(63), rel(-4)], 0xB7FF_FFE1),
        v(Mn::Br, &[x(16)], 0xD61F_0200),
        v(Mn::Blr, &[x(8)], 0xD63F_0100),
        v(Mn::Ret, &[], 0xD65F_03C0),
        v(Mn::Ret, &[x(1)], 0xD65F_0020),
        v(Mn::Nop, &[], 0xD503_201F),
        v(Mn::Yield, &[], 0xD503_203F),
        v(Mn::Wfe, &[], 0xD503_205F),
        v(Mn::Wfi, &[], 0xD503_207F),
        v(Mn::Sev, &[], 0xD503_209F),
        v(Mn::Sevl, &[], 0xD503_20BF),
        v(Mn::Isb, &[], 0xD503_3FDF),
        v(Mn::Dsb, &[bar("sy")], 0xD503_3F9F),
        v(Mn::Dsb, &[bar("ish")], 0xD503_3B9F),
        v(Mn::Dsb, &[bar("ishst")], 0xD503_3A9F),
        v(Mn::Dsb, &[bar("nsh")], 0xD503_379F),
        v(Mn::Dmb, &[bar("ish")], 0xD503_3BBF),
        v(Mn::Dmb, &[bar("ishld")], 0xD503_39BF),
        v(Mn::Dmb, &[bar("sy")], 0xD503_3FBF),
        v(Mn::Dmb, &[bar("oshst")], 0xD503_32BF),
        v(Mn::Svc, &[i(0)], 0xD400_0001),
        v(Mn::Svc, &[i(0x1234)], 0xD402_4681),
        v(Mn::Hvc, &[i(0)], 0xD400_0002),
        v(Mn::Smc, &[i(0)], 0xD400_0003),
        v(Mn::Brk, &[i(1)], 0xD420_0020),
        v(Mn::Eret, &[], 0xD69F_03E0),
        v(Mn::Mrs, &[x(0), sr("currentel")], 0xD538_4240),
        v(Mn::Msr, &[sr("vbar_el1"), x(0)], 0xD518_C000),
        v(Mn::Mrs, &[x(1), sr("mpidr_el1")], 0xD538_00A1),
        v(Mn::Msr, &[sr("sctlr_el1"), x(0)], 0xD518_1000),
        v(Mn::Mrs, &[x(0), sr("cntpct_el0")], 0xD53B_E020),
        v(Mn::Msr, &[sr("hcr_el2"), x(0)], 0xD51C_1100),
        v(Mn::Mrs, &[x(2), sr("fpcr")], 0xD53B_4402),
        v(Mn::Mrs, &[x(0), srx(3, 0, 15, 2, 0)], 0xD538_F200),
        v(Mn::Msr, &[ps(PState::DaifSet), i(2)], 0xD503_42DF),
        v(Mn::Msr, &[ps(PState::DaifClr), i(15)], 0xD503_4FFF),
        v(Mn::Msr, &[ps(PState::SpSel), i(1)], 0xD500_41BF),
        v(Mn::Tlbi, &[op(Mn::Tlbi, "vmalle1")], 0xD508_871F),
        v(Mn::Tlbi, &[op(Mn::Tlbi, "vae1"), x(0)], 0xD508_8720),
        v(Mn::Tlbi, &[op(Mn::Tlbi, "vmalle1is")], 0xD508_831F),
        v(Mn::Tlbi, &[op(Mn::Tlbi, "alle2")], 0xD50C_871F),
        v(Mn::Dc, &[op(Mn::Dc, "civac"), x(0)], 0xD50B_7E20),
        v(Mn::Dc, &[op(Mn::Dc, "zva"), x(1)], 0xD50B_7421),
        v(Mn::Dc, &[op(Mn::Dc, "ivac"), x(2)], 0xD508_7622),
        v(Mn::Dc, &[op(Mn::Dc, "cvau"), x(3)], 0xD50B_7B23),
        v(Mn::Ic, &[op(Mn::Ic, "iallu")], 0xD508_751F),
        v(Mn::Ic, &[op(Mn::Ic, "ivau"), x(0)], 0xD50B_7520),
        v(Mn::Ic, &[op(Mn::Ic, "ialluis")], 0xD508_711F),
        v(Mn::At, &[op(Mn::At, "s1e1r"), x(0)], 0xD508_7800),
        v(Mn::Fmov, &[d(0), d(1)], 0x1E60_4020),
        v(Mn::Fmov, &[s(0), s(1)], 0x1E20_4020),
        v(Mn::Fmov, &[x(0), d(1)], 0x9E66_0020),
        v(Mn::Fmov, &[d(0), x(1)], 0x9E67_0020),
        v(Mn::Fmov, &[w(0), s(1)], 0x1E26_0020),
        v(Mn::Fmov, &[s(0), w(1)], 0x1E27_0020),
        v(Mn::Fadd, &[d(0), d(1), d(2)], 0x1E62_2820),
        v(Mn::Fsub, &[s(0), s(1), s(2)], 0x1E22_3820),
        v(Mn::Fmul, &[d(0), d(1), d(2)], 0x1E62_0820),
        v(Mn::Fdiv, &[d(0), d(1), d(2)], 0x1E62_1820),
        v(Mn::Fneg, &[d(0), d(1)], 0x1E61_4020),
        v(Mn::Fabs, &[s(0), s(1)], 0x1E20_C020),
        v(Mn::Fsqrt, &[d(0), d(1)], 0x1E61_C020),
        v(Mn::Fcmp, &[d(0), d(1)], 0x1E61_2000),
        v(Mn::Fcmp, &[s(0), i(0)], 0x1E20_2008),
        v(Mn::Fcvt, &[d(0), s(1)], 0x1E22_C020),
        v(Mn::Fcvt, &[s(0), d(1)], 0x1E62_4020),
        v(Mn::Scvtf, &[d(0), x(1)], 0x9E62_0020),
        v(Mn::Scvtf, &[s(0), w(1)], 0x1E22_0020),
        v(Mn::Ucvtf, &[d(0), w(1)], 0x1E63_0020),
        v(Mn::Fcvtzs, &[x(0), d(1)], 0x9E78_0020),
        v(Mn::Fcvtzs, &[w(0), s(1)], 0x1E38_0020),
        v(Mn::Fcvtzu, &[x(0), s(1)], 0x9E39_0020),
    ]
}

#[test]
fn canonical_vectors() {
    for (mn, ops, word) in canon() {
        check(mn, &ops, word);
    }
}

/// Writes `canon` as `word<TAB>text` lines to the file in A64_VECTORS for scripts/a64-decode-test.ps1.
#[test]
#[ignore]
fn dump_vectors() {
    let path = std::env::var("A64_VECTORS").expect("A64_VECTORS names the output file");
    let mut s = String::new();
    for (mn, ops, word) in canon() {
        s.push_str(&format!("{:08x}\t{}\n", word, text(mn, &ops)));
    }
    std::fs::write(path, s).unwrap();
}

#[test]
fn forms_that_decode_under_another_name() {
    check(Mn::Add, &[x(0), x(1), i(0x1000)], 0x9140_0420);
    check(Mn::Add, &[x(0), x(1), i(1), lsl(0)], 0x9100_0420);
    check(Mn::Movz, &[x(0), i(0x1234)], 0xD282_4680);
    check(Mn::Movz, &[x(0), i(1), lsl(16)], 0xD2A0_0020);
    check(Mn::Movz, &[x(0), i(0), lsl(48)], 0xD2E0_0000);
    check(Mn::Movn, &[x(2), i(5)], 0x9280_00A2);
    check(Mn::Movn, &[w(0), i(0)], 0x1280_0000);
    check(Mn::Mov, &[w(0), i(0xFFFF_FFFF)], 0x1280_0000);
    check(Mn::Mov, &[w(0), i(0)], 0x5280_0000);
    check(Mn::Orr, &[x(0), xzr(), i(0x5555_5555_5555_5555)], 0xB200_F3E0);
    check(Mn::Orr, &[x(0), xzr(), x(1)], 0xAA01_03E0);
    check(Mn::Mov, &[w(0), wzr()], 0x2A1F_03E0);
    check(Mn::Orn, &[x(0), xzr(), x(1)], 0xAA21_03E0);
    check(Mn::Ands, &[xzr(), x(1), x(2)], 0xEA02_003F);
    check(Mn::Subs, &[xzr(), x(0), x(1)], 0xEB01_001F);
    check(Mn::Sub, &[x(0), xzr(), x(1)], 0xCB01_03E0);
    check(Mn::Add, &[x(29), sp(), i(0)], 0x9100_03FD);
    check(Mn::Add, &[sp(), sp(), x(0), ext(UXTX, -1)], 0x8B20_63FF);
    check(Mn::Add, &[sp(), sp(), x(0), lsl(0)], 0x8B20_63FF);
    check(Mn::Add, &[wsp(), wsp(), w(0)], 0x0B20_43FF);
    check(Mn::Ubfm, &[x(0), x(1), i(61), i(60)], 0xD37D_F020);
    check(Mn::Ubfm, &[x(0), x(1), i(4), i(11)], 0xD344_2C20);
    check(Mn::Sbfm, &[x(0), x(1), i(0), i(31)], 0x9340_7C20);
    check(Mn::Sbfx, &[w(0), w(1), i(0), i(16)], 0x1300_3C20);
    check(Mn::Extr, &[x(0), x(1), x(1), i(8)], 0x93C1_2020);
    check(Mn::Madd, &[x(0), x(1), x(2), xzr()], 0x9B02_7C20);
    check(Mn::Csinc, &[x(0), xzr(), xzr(), c(Cond::NE)], 0x9A9F_17E0);
    check(Mn::Ldr, &[x(0), mo(x(1), -8)], 0xF85F_8020);
    check(Mn::Ldr, &[x(0), mo(x(1), 4)], 0xF840_4020);
    check(Mn::Ldr, &[x(0), mo(x(1), 32760)], 0xF97F_FC20);
    check(Mn::Str, &[x(0), mo(sp(), 255)], 0xF80F_F3E0);
    check(Mn::Ldrb, &[w(0), mr(x(1), x(2), UXTX, 0)], 0x3862_7820);
    check(Mn::Ldr, &[x(0), mr(x(1), x(2), UXTX, 0)], 0xF862_6820);
    check(Mn::Isb, &[bar("sy")], 0xD503_3FDF);
    check(Mn::Tbz, &[x(0), i(3), rel(8)], 0x3618_0040);
}

#[test]
fn rejected_forms() {
    fails(Mn::Add, &[x(0), w(1), i(1)], "registers of different widths");
    fails(Mn::Add, &[x(0), x(1), i(4096 + 1)], "immediate out of range");
    fails(Mn::Add, &[x(0), x(1), i(-1)], "immediate out of range");
    fails(Mn::Add, &[x(0), x(1), i(1), lsl(1)], "lsl #0 or lsl #12");
    fails(Mn::Add, &[x(0), xzr(), i(1)], "zero register is not allowed");
    fails(Mn::Adds, &[sp(), x(1), i(1)], "sp is not allowed");
    fails(Mn::Add, &[x(0), x(1), x(2), ror(1)], "ror is not allowed");
    fails(Mn::Add, &[x(0), x(1), x(2), lsl(64)], "shift amount out of range");
    fails(Mn::Add, &[w(0), w(1), w(2), lsl(32)], "shift amount out of range");
    fails(Mn::Add, &[x(0), x(1), x(2), ext(SXTW, -1)], "must be a w register");
    fails(Mn::Add, &[x(0), x(1), w(2), ext(UXTX, -1)], "must be an x register");
    fails(Mn::Add, &[x(0), x(1), w(2), ext(UXTW, 5)], "extend amount out of range");
    fails(Mn::Add, &[x(0), sp(), x(2), asr(1)], "only lsl may follow");
    fails(Mn::Add, &[x(0), x(1), sp()], "sp is not allowed");
    fails(Mn::Mov, &[x(0), i(0x1234_5678)], "needs movz and movk");
    fails(Mn::Mov, &[w(0), i(0x1_0000_0000)], "immediate out of range");
    fails(Mn::Mov, &[x(0), w(1)], "registers of different widths");
    fails(Mn::Mov, &[xzr(), i(0x5555_5555_5555_5555)], "zero register is not allowed");
    fails(Mn::Movz, &[x(0), i(0x10000)], "immediate out of range");
    fails(Mn::Movz, &[w(0), i(1), lsl(32)], "multiple of 16");
    fails(Mn::Movk, &[x(0), i(1), lsl(8)], "multiple of 16");
    fails(Mn::And, &[x(0), x(1), i(0)], "not a bitmask");
    fails(Mn::And, &[x(0), x(1), i(-1)], "not a bitmask");
    fails(Mn::And, &[x(0), x(1), i(0x1234)], "not a bitmask");
    fails(Mn::Bic, &[x(0), x(1), i(0xFF)], "no immediate form");
    fails(Mn::Ands, &[sp(), x(1), i(0xFF)], "sp is not allowed");
    fails(Mn::Lsl, &[x(0), x(1), i(64)], "shift amount out of range");
    fails(Mn::Lsr, &[w(0), w(1), i(32)], "shift amount out of range");
    fails(Mn::Ubfx, &[x(0), x(1), i(60), i(5)], "bit field out of range");
    fails(Mn::Ubfx, &[x(0), x(1), i(0), i(0)], "bit field out of range");
    fails(Mn::Ubfm, &[w(0), w(1), i(32), i(0)], "bit position out of range");
    fails(Mn::Uxtb, &[x(0), w(1)], "needs a w register");
    fails(Mn::Sxtw, &[w(0), w(1)], "needs an x register");
    fails(Mn::Sxtb, &[x(0), x(1)], "needs a w register");
    fails(Mn::Adr, &[x(0), rel(1 << 20)], "address out of range");
    fails(Mn::Adr, &[w(0), rel(0)], "needs an x register");
    fails(Mn::Adrp, &[x(0), rel(0x800)], "multiple of 4096");
    fails(Mn::Smulh, &[w(0), w(1), w(2)], "needs x registers");
    fails(Mn::Madd, &[x(0), x(1), x(2)], "expected four registers");
    fails(Mn::Cset, &[x(0), c(Cond::AL)], "al and nv");
    fails(Mn::Rev32, &[w(0), w(1)], "needs x registers");
    fails(Mn::Ldr, &[x(0), mo(x(1), 32768)], "offset out of range");
    fails(Mn::Ldr, &[x(0), mo(x(1), -257)], "offset out of range");
    fails(Mn::Ldr, &[x(0), mo(w(1), 0)], "base must be an x register");
    fails(Mn::Ldr, &[x(0), mo(xzr(), 0)], "base must be an x register");
    fails(Mn::Ldr, &[sp(), mo(x(1), 0)], "sp is not allowed");
    fails(Mn::Ldr, &[x(1), mpost(x(1), 8)], "writeback to the loaded");
    fails(Mn::Ldr, &[x(0), mpre(x(1), 256)], "offset out of range");
    fails(Mn::Ldr, &[x(0), mr(x(1), w(2), UXTX, -1)], "does not fit the extend");
    fails(Mn::Ldr, &[x(0), mr(x(1), x(2), UXTW, -1)], "does not fit the extend");
    fails(Mn::Ldr, &[x(0), mr(x(1), x(2), UXTX, 2)], "index shift");
    fails(Mn::Ldr, &[x(0), mr(x(1), sp(), UXTX, -1)], "sp is not allowed");
    fails(Mn::Ldrb, &[x(0), mo(x(1), 0)], "needs a w register");
    fails(Mn::Ldrsw, &[w(0), mo(x(1), 0)], "needs an x register");
    fails(Mn::Ldrb, &[d(0), mo(x(1), 0)], "needs a general register");
    fails(Mn::Ldur, &[x(0), mo(x(1), 256)], "offset out of range");
    fails(Mn::Ldur, &[x(0), mpre(x(1), 8)], "no writeback form");
    fails(Mn::Ldur, &[x(0), mr(x(1), x(2), UXTX, -1)], "no register offset form");
    fails(Mn::Str, &[x(0), rel(8)], "no literal form");
    fails(Mn::Ldr, &[x(0), rel(2)], "multiple of 4");
    fails(Mn::Ldr, &[x(0), rel(1 << 20)], "out of range");
    fails(Mn::Ldp, &[x(0), x(0), mo(sp(), 0)], "loads one register twice");
    fails(Mn::Ldp, &[x(0), w(1), mo(sp(), 0)], "registers of different widths");
    fails(Mn::Ldp, &[d(0), s(1), mo(sp(), 0)], "registers of different sizes");
    fails(Mn::Ldp, &[x(0), d(1), mo(sp(), 0)], "two registers of one kind");
    fails(Mn::Ldp, &[x(0), x(1), mo(sp(), 4)], "not a multiple of the access size");
    fails(Mn::Stp, &[x(0), x(1), mo(sp(), 512)], "offset out of range");
    fails(Mn::Stp, &[x(0), x(1), mpre(x(0), -16)], "writeback to the loaded");
    fails(Mn::Ldp, &[x(0), x(1), mr(sp(), x(2), UXTX, -1)], "no register offset form");
    fails(Mn::Ldxr, &[x(0), mo(x(1), 8)], "only a base register");
    fails(Mn::Ldxrb, &[x(0), mo(x(1), 0)], "needs a w register");
    fails(Mn::Stxr, &[x(2), x(0), mo(x(1), 0)], "needs a w register");
    fails(Mn::Stxr, &[w(0), x(0), mo(x(1), 0)], "must differ");
    fails(Mn::Stxr, &[w(1), x(0), mo(x(1), 0)], "must differ");
    fails(Mn::Stxr, &[x(0), mo(x(1), 0)], "expected a status register");
    fails(Mn::B, &[rel(2)], "multiple of 4");
    fails(Mn::B, &[rel(1 << 27)], "out of range");
    fails(Mn::Bcond(Cond::EQ), &[rel(1 << 20)], "out of range");
    fails(Mn::Tbz, &[w(0), i(32), rel(0)], "need an x register");
    fails(Mn::Tbz, &[x(0), i(64), rel(0)], "bit number out of range");
    fails(Mn::Tbz, &[x(0), i(1), rel(1 << 15)], "out of range");
    fails(Mn::Br, &[w(0)], "needs an x register");
    fails(Mn::Nop, &[i(0)], "takes no operands");
    fails(Mn::Dsb, &[], "barrier option");
    fails(Mn::Svc, &[i(0x10000)], "immediate out of range");
    fails(Mn::Mrs, &[w(0), sr("currentel")], "needs an x register");
    fails(Mn::Mrs, &[x(0), srx(1, 0, 7, 5, 0)], "not a system register");
    fails(Mn::Msr, &[ps(PState::DaifSet), i(16)], "immediate out of range");
    fails(Mn::Tlbi, &[op(Mn::Tlbi, "vae1")], "needs a register");
    fails(Mn::Tlbi, &[op(Mn::Tlbi, "vmalle1"), x(0)], "takes no register");
    fails(Mn::Dc, &[op(Mn::Ic, "ivau"), x(0)], "unknown operation");
    fails(Mn::Fmov, &[d(0), s(1)], "registers of different sizes");
    fails(Mn::Fmov, &[x(0), s(1)], "registers of different sizes");
    fails(Mn::Fmov, &[w(0), d(1)], "registers of different sizes");
    fails(Mn::Fadd, &[d(0), d(1), s(2)], "registers of different sizes");
    fails(Mn::Fadd, &[q(0), q(1), q(2)], "needs an s or d register");
    fails(Mn::Fcvt, &[d(0), d(1)], "converts between s and d");
    fails(Mn::Fcmp, &[d(0), i(1)], "only with #0.0");
    fails(Mn::Fmov, &[x(0), x(1)], "expected a floating-point register");
    fails(Mn::Fadd, &[d(0), d(1)], "unsupported operand combination");
}

#[test]
fn bitmask_immediates() {
    assert_eq!(bitmask(0xFF, true), Some((1, 0, 7)));
    assert_eq!(bitmask(0xFF, false), Some((0, 0, 7)));
    assert_eq!(bitmask(0x5555_5555_5555_5555, true), Some((0, 0, 0x3C)));
    assert_eq!(bitmask(0x8000_0000_0000_0000, true), Some((1, 1, 0)));
    assert_eq!(bitmask(0x0F0F_0F0F, false), Some((0, 0, 0x33)));
    assert_eq!(bitmask(0xFFFF_0000_FFFF_0000, true), Some((0, 16, 15)));
    assert_eq!(bitmask(0x7FFF_FFFF_FFFF_FFFF, true), Some((1, 0, 62)));
    assert_eq!(bitmask(0xFFFF_FFFE, false), Some((0, 31, 30)));
    assert_eq!(bitmask(0, true), None);
    assert_eq!(bitmask(u64::MAX, true), None);
    assert_eq!(bitmask(0xFFFF_FFFF, false), None);
    assert_eq!(bitmask(0x1234, true), None);
    assert_eq!(bitmask(0b101, true), None);
}

#[test]
fn relative_fields() {
    let mut out = Vec::new();
    assert_eq!(encode(Mn::B, &[rel(0)], &mut out).unwrap().rel, Some(RelKind::B26));
    assert_eq!(encode(Mn::Bcond(Cond::EQ), &[rel(0)], &mut out).unwrap().rel, Some(RelKind::B19));
    assert_eq!(encode(Mn::Cbz, &[x(0), rel(0)], &mut out).unwrap().rel, Some(RelKind::B19));
    assert_eq!(encode(Mn::Ldr, &[x(0), rel(0)], &mut out).unwrap().rel, Some(RelKind::B19));
    assert_eq!(encode(Mn::Tbnz, &[w(0), i(0), rel(0)], &mut out).unwrap().rel, Some(RelKind::B14));
    assert_eq!(encode(Mn::Adr, &[x(0), rel(0)], &mut out).unwrap().rel, Some(RelKind::Adr));
    assert_eq!(encode(Mn::Adrp, &[x(0), rel(0)], &mut out).unwrap().rel, Some(RelKind::Adrp));
    assert_eq!(encode(Mn::Add, &[x(0), x(1), i(0)], &mut out).unwrap().rel, None);
    assert_eq!(patch(0x1400_0000, RelKind::B26, -4), Ok(0x17FF_FFFF));
    assert_eq!(patch(0x9400_0400, RelKind::B26, 8), Ok(0x9400_0002));
    assert_eq!(patch(0x54FF_FFC1, RelKind::B19, 8), Ok(0x5400_0041));
    assert_eq!(patch(0x3618_0040, RelKind::B14, -4), Ok(0x361F_FFE0));
    assert_eq!(patch(0x1000_0080, RelKind::Adr, -4), Ok(0x10FF_FFE0));
    assert_eq!(patch(0xB000_0000, RelKind::Adrp, -0x2000), Ok(0xD0FF_FFE0));
    assert!(patch(0x1400_0000, RelKind::B26, 2).is_err());
    assert!(patch(0x3600_0000, RelKind::B14, 1 << 15).is_err());
    assert!(patch(0x9000_0000, RelKind::Adrp, 0x800).is_err());
}

#[test]
fn names_round_trip() {
    for (name, mn) in [("add", Mn::Add), ("ldaxrh", Mn::Ldaxrh), ("fcvtzu", Mn::Fcvtzu), ("b", Mn::B), ("b.eq", Mn::Bcond(Cond::EQ)), ("b.lo", Mn::Bcond(Cond::LO))] {
        assert_eq!(Mn::from_name(name), Some(mn));
        assert_eq!(mn.name(), name);
    }
    assert_eq!(Mn::from_name("b.cc"), Some(Mn::Bcond(Cond::LO)));
    assert_eq!(Mn::from_name("b.cs"), Some(Mn::Bcond(Cond::HS)));
    assert_eq!(Mn::from_name("b.xx"), None);
    assert_eq!(Mn::from_name("mov.x"), None);
    for name in ["x0", "x30", "w7", "sp", "wsp", "xzr", "wzr"] {
        assert_eq!(Reg::from_name(name).map(|r| r.name()), Some(name.to_string()));
    }
    for name in ["x31", "w31", "x01", "x", "r0", "x100"] {
        assert_eq!(Reg::from_name(name), None, "{}", name);
    }
    for name in ["s0", "d31", "q15"] {
        assert_eq!(FReg::from_name(name).map(|f| f.name()), Some(name.to_string()));
    }
    assert_eq!(FReg::from_name("d32"), None);
    assert_eq!(FReg::from_name("v0"), None);
    assert_eq!(Cond::from_name("ge"), Some(Cond::GE));
    assert_eq!(Cond::EQ.invert(), Cond::NE);
    assert_eq!(Cond::GT.invert(), Cond::LE);
    assert_eq!(ExtendKind::from_name("sxtw"), Some(SXTW));
    assert_eq!(ExtendKind::from_name("lsl"), None);
    assert_eq!(ShiftKind::from_name("ror"), Some(ShiftKind::Ror));
    assert_eq!(PState::from_name("daifclr"), Some(PState::DaifClr));
    assert_eq!(sysreg_name(sysreg(3, 0, 4, 2, 2)), "currentel");
    assert_eq!(sysreg_name(sysreg(3, 0, 15, 2, 0)), "s3_0_c15_c2_0");
    assert_eq!(sysreg_lookup("vbar_el1"), Some(sysreg(3, 0, 12, 0, 0)));
    assert_eq!(sysreg_lookup("vbar_el9"), None);
    assert_eq!(sysreg_parse("s3_0_c15_c2_0"), Some(0xC790));
    assert_eq!(sysreg_parse("currentel"), Some(0xC212));
    assert_eq!(sysreg_parse("s2_0_c0_c2_2"), Some(0x8012));
    for bad in ["s3_0_c16_c2_0", "s3_0_c1_c2", "s3_8_c1_c2_0", "s3_0_1_c2_0", "s3_0_c1_c2_0_1", "s03_0_c1_c2_0"] {
        assert_eq!(sysreg_parse(bad), None, "{}", bad);
    }
    assert_eq!(sysop_lookup(Mn::Dc, "civac"), Some(sysop(3, 7, 14, 1)));
    assert_eq!(sysop_lookup(Mn::Ic, "civac"), None);
    assert_eq!(barrier_lookup("ish"), Some(11));
    assert_eq!(barrier_lookup(""), None);
    assert_eq!(barrier_name(0), "#0");
    assert_eq!(text(Mn::Ldr, &[x(0), mr(x(1), w(2), SXTW, 3)]), "ldr x0, [x1, w2, sxtw #3]");
    assert_eq!(text(Mn::Ldr, &[x(0), mr(x(1), x(2), UXTX, -1)]), "ldr x0, [x1, x2]");
    assert_eq!(text(Mn::Str, &[x(0), mpre(sp(), -16)]), "str x0, [sp, #-0x10]!");
    assert_eq!(text(Mn::Ldp, &[x(29), x(30), mpost(sp(), 16)]), "ldp x29, x30, [sp], #0x10");
    assert_eq!(text(Mn::Bcond(Cond::NE), &[rel(-8)]), "b.ne $-8");
    assert_eq!(text(Mn::Fcmp, &[d(0), i(0)]), "fcmp d0, #0.0");
    assert_eq!(text(Mn::Add, &[x(0), x(1), w(2), ext(UXTB, 1)]), "add x0, x1, w2, uxtb #1");
    assert_eq!(text(Mn::Tlbi, &[op(Mn::Tlbi, "vae1is"), x(3)]), "tlbi vae1is, x3");
    assert_eq!(text(Mn::Msr, &[ps(PState::DaifSet), i(2)]), "msr daifset, #2");
}
