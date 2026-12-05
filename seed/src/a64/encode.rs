//! Instruction encoder for AArch64: one 32-bit word per instruction, no optimizations.

use super::text::text;
use super::types::*;

type R<T> = Result<T, String>;

/// The field of a word that holds a PC-relative offset: b and bl, b.cond with cbz, cbnz and ldr literal, tbz and tbnz, adr, adrp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelKind {
    B26,
    B19,
    B14,
    Adr,
    Adrp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Encoded {
    pub word: u32,
    pub rel: Option<RelKind>,
}

/// Encodes one instruction and appends its four bytes to `out`.
pub fn encode(mn: Mn, ops: &[Operand], out: &mut Vec<u8>) -> R<Encoded> {
    let e = encode_word(mn, ops).map_err(|err| format!("{}: {}", text(mn, ops), err))?;
    out.extend_from_slice(&e.word.to_le_bytes());
    Ok(e)
}

/// Puts a byte offset into the PC-relative field of a word, as a layout does for symbols; adrp takes the offset between the pages.
pub fn patch(word: u32, kind: RelKind, off: i64) -> R<u32> {
    Ok(match kind {
        RelKind::B26 => word & !0x03FF_FFFF | rel_field(off, 26)?,
        RelKind::B19 => word & !(0x7FFFF << 5) | rel_field(off, 19)? << 5,
        RelKind::B14 => word & !(0x3FFF << 5) | rel_field(off, 14)? << 5,
        RelKind::Adr => word & !(3 << 29 | 0x7FFFF << 5) | adr_field(off)?,
        RelKind::Adrp => word & !(3 << 29 | 0x7FFFF << 5) | adr_field(page(off)?)?,
    })
}

fn err<T>(s: &str) -> R<T> {
    Err(s.to_string())
}

fn plain(word: u32) -> R<Encoded> {
    Ok(Encoded { word, rel: None })
}

fn rel_field(off: i64, bits: u32) -> R<u32> {
    if off & 3 != 0 {
        return err("branch target not a multiple of 4");
    }
    let v = off >> 2;
    let lim = 1i64 << (bits - 1);
    if v < -lim || v >= lim {
        return err("branch target out of range");
    }
    Ok(v as u32 & ((1u32 << bits) - 1))
}

fn adr_field(v: i64) -> R<u32> {
    if !(-(1 << 20)..1 << 20).contains(&v) {
        return err("address out of range");
    }
    let u = v as u32;
    Ok((u & 3) << 29 | (u >> 2 & 0x7FFFF) << 5)
}

fn page(off: i64) -> R<i64> {
    if off & 0xFFF != 0 {
        return err("page offset not a multiple of 4096");
    }
    Ok(off >> 12)
}

fn reg(op: &Operand) -> R<Reg> {
    match op {
        Operand::Reg(r) => Ok(*r),
        _ => err("expected a general register"),
    }
}

/// A register in a field where 31 is the zero register.
fn zreg(op: &Operand) -> R<Reg> {
    let r = reg(op)?;
    if r.is_sp() {
        return err("sp is not allowed here");
    }
    Ok(r)
}

/// A register in a field where 31 is the stack pointer.
fn sreg(op: &Operand) -> R<Reg> {
    let r = reg(op)?;
    if r.is_zr() {
        return err("the zero register is not allowed here");
    }
    Ok(r)
}

fn xreg(op: &Operand) -> R<Reg> {
    let r = zreg(op)?;
    if !r.x {
        return err("needs an x register");
    }
    Ok(r)
}

fn wreg(op: &Operand) -> R<Reg> {
    let r = zreg(op)?;
    if r.x {
        return err("needs a w register");
    }
    Ok(r)
}

fn same(a: Reg, b: Reg) -> R<()> {
    if a.x != b.x {
        return err("registers of different widths");
    }
    Ok(())
}

fn sf(r: Reg) -> u32 {
    r.x as u32
}

fn n(r: Reg) -> u32 {
    r.n as u32
}

fn bits(r: Reg) -> i64 {
    if r.x { 64 } else { 32 }
}

/// An immediate of a w register's operation as 32 bits, signed or unsigned.
fn value_for(r: Reg, v: i64) -> R<u64> {
    if r.x {
        return Ok(v as u64);
    }
    if !(-(1i64 << 31)..=0xFFFF_FFFF).contains(&v) {
        return err("immediate out of range");
    }
    Ok(v as u64 & 0xFFFF_FFFF)
}

fn amount_ok(r: Reg, a: u8) -> R<()> {
    if a as i64 >= bits(r) {
        return err("shift amount out of range");
    }
    Ok(())
}

/// The N, immr and imms fields of a logical immediate, or None when the value is no rotated run of ones in a repeated element.
pub fn bitmask(value: u64, x: bool) -> Option<(u32, u32, u32)> {
    let v = if x {
        value
    } else {
        let l = value & 0xFFFF_FFFF;
        l | l << 32
    };
    if v == 0 || v == u64::MAX {
        return None;
    }
    let mut size = 64u32;
    while size > 2 {
        let half = size / 2;
        let mask = (1u64 << half) - 1;
        if v & mask != (v >> half) & mask {
            break;
        }
        size = half;
    }
    let mask = if size == 64 { u64::MAX } else { (1u64 << size) - 1 };
    let e = v & mask;
    let ones = e.count_ones();
    let run = (1u64 << ones) - 1;
    for r in 0..size {
        let rot = if r == 0 { e } else { (e >> r | e << (size - r)) & mask };
        if rot == run {
            let immr = (size - r) % size;
            let imms = (!(size * 2 - 1) & 0x3F) | (ones - 1);
            return Some(((size == 64) as u32, immr, imms));
        }
    }
    None
}

fn encode_word(mn: Mn, ops: &[Operand]) -> R<Encoded> {
    use Mn::*;
    match mn {
        Add | Adds | Sub | Subs => plain(addsub(mn, ops)?),
        Cmp | Cmn => {
            let a = ops.first().ok_or("expected a register")?;
            let mut v = vec![Operand::Reg(reg(a)?.zr())];
            v.extend_from_slice(ops);
            plain(addsub(if mn == Cmp { Subs } else { Adds }, &v)?)
        }
        Neg | Negs => {
            let d = ops.first().ok_or("expected a register")?;
            let mut v = vec![*d, Operand::Reg(reg(d)?.zr())];
            v.extend_from_slice(&ops[1..]);
            plain(addsub(if mn == Neg { Sub } else { Subs }, &v)?)
        }
        Mov => plain(mov(ops)?),
        Movz | Movn | Movk => plain(movw(mn, ops)?),
        And | Ands | Orr | Eor | Bic | Bics | Orn | Eon => plain(logical(mn, ops)?),
        Tst => {
            let a = ops.first().ok_or("expected a register")?;
            let mut v = vec![Operand::Reg(reg(a)?.zr())];
            v.extend_from_slice(ops);
            plain(logical(Ands, &v)?)
        }
        Mvn => {
            let d = ops.first().ok_or("expected a register")?;
            let mut v = vec![*d, Operand::Reg(reg(d)?.zr())];
            v.extend_from_slice(&ops[1..]);
            plain(logical(Orn, &v)?)
        }
        Lsl | Lsr | Asr | Ror => plain(shift(mn, ops)?),
        Ubfm | Sbfm | Ubfx | Sbfx | Ubfiz | Sbfiz => plain(bitfield_op(mn, ops)?),
        Uxtb | Uxth | Sxtb | Sxth | Sxtw => plain(extend_op(mn, ops)?),
        Extr => match ops {
            [d, a, m, Operand::Imm(lsb)] => {
                let (rd, rn, rm) = (zreg(d)?, zreg(a)?, zreg(m)?);
                same(rd, rn)?;
                same(rd, rm)?;
                if !(0..bits(rd)).contains(lsb) {
                    return err("bit position out of range");
                }
                plain(extr(rd, rn, rm, *lsb as u32))
            }
            _ => err("expected three registers and an immediate"),
        },
        Adr | Adrp => match ops {
            [d, Operand::Rel(off)] => {
                let rd = xreg(d)?;
                if mn == Adr {
                    Ok(Encoded { word: 0x1000_0000 | adr_field(*off)? | n(rd), rel: Some(RelKind::Adr) })
                } else {
                    Ok(Encoded { word: 0x9000_0000 | adr_field(page(*off)?)? | n(rd), rel: Some(RelKind::Adrp) })
                }
            }
            _ => err("expected a register and a target"),
        },
        Madd | Msub | Mul | Smulh | Umulh | Udiv | Sdiv => plain(muldiv(mn, ops)?),
        Csel | Csinc | Csinv | Csneg | Cset | Csetm | Cinc | Cneg => plain(csel_op(mn, ops)?),
        Clz | Rbit | Rev | Rev16 | Rev32 => match ops {
            [d, a] => {
                let (rd, rn) = (zreg(d)?, zreg(a)?);
                same(rd, rn)?;
                let opcode = match mn {
                    Rbit => 0,
                    Rev16 => 1,
                    Rev32 if rd.x => 2,
                    Rev32 => return err("needs x registers"),
                    Rev if rd.x => 3,
                    Rev => 2,
                    _ => 4,
                };
                plain(sf(rd) << 31 | 0x5AC0_0000 | opcode << 10 | n(rn) << 5 | n(rd))
            }
            _ => err("expected two registers"),
        },
        Ldr | Str | Ldrb | Strb | Ldrh | Strh | Ldrsb | Ldrsh | Ldrsw | Ldur | Stur | Ldurb | Sturb | Ldurh | Sturh | Ldursb | Ldursh | Ldursw => ldst(mn, ops),
        Ldp | Stp => plain(ldstp(mn, ops)?),
        Ldxr | Stxr | Ldaxr | Stlxr | Ldxrb | Stxrb | Ldaxrb | Stlxrb | Ldxrh | Stxrh | Ldaxrh | Stlxrh | Ldar | Stlr | Ldarb | Stlrb | Ldarh | Stlrh => {
            plain(exclusive(mn, ops)?)
        }
        Clrex => match ops {
            [] => plain(0xD503_3F5F),
            _ => err("takes no operands"),
        },
        B | Bl => match ops {
            [Operand::Rel(off)] => Ok(Encoded { word: if mn == B { 0x1400_0000 } else { 0x9400_0000 } | rel_field(*off, 26)?, rel: Some(RelKind::B26) }),
            _ => err("expected a target"),
        },
        Bcond(c) => match ops {
            [Operand::Rel(off)] => Ok(Encoded { word: 0x5400_0000 | rel_field(*off, 19)? << 5 | c.0 as u32, rel: Some(RelKind::B19) }),
            _ => err("expected a target"),
        },
        Cbz | Cbnz => match ops {
            [t, Operand::Rel(off)] => {
                let rt = zreg(t)?;
                let word = sf(rt) << 31 | 0x3400_0000 | ((mn == Cbnz) as u32) << 24 | rel_field(*off, 19)? << 5 | n(rt);
                Ok(Encoded { word, rel: Some(RelKind::B19) })
            }
            _ => err("expected a register and a target"),
        },
        Tbz | Tbnz => match ops {
            [t, Operand::Imm(bit), Operand::Rel(off)] => {
                let rt = zreg(t)?;
                if !(0..64).contains(bit) {
                    return err("bit number out of range");
                }
                if *bit >= 32 && !rt.x {
                    return err("bit numbers from 32 need an x register");
                }
                let b = *bit as u32;
                let word = (b >> 5) << 31 | 0x3600_0000 | ((mn == Tbnz) as u32) << 24 | (b & 31) << 19 | rel_field(*off, 14)? << 5 | n(rt);
                Ok(Encoded { word, rel: Some(RelKind::B14) })
            }
            _ => err("expected a register, a bit number and a target"),
        },
        Br | Blr => match ops {
            [a] => plain(if mn == Br { 0xD61F_0000 } else { 0xD63F_0000 } | n(xreg(a)?) << 5),
            _ => err("expected a register"),
        },
        Ret => match ops {
            [] => plain(0xD65F_03C0),
            [a] => plain(0xD65F_0000 | n(xreg(a)?) << 5),
            _ => err("expected at most a register"),
        },
        Nop | Yield | Wfe | Wfi | Sev | Sevl | Eret => {
            if !ops.is_empty() {
                return err("takes no operands");
            }
            plain(match mn {
                Nop => 0xD503_201F,
                Yield => 0xD503_203F,
                Wfe => 0xD503_205F,
                Wfi => 0xD503_207F,
                Sev => 0xD503_209F,
                Sevl => 0xD503_20BF,
                _ => 0xD69F_03E0,
            })
        }
        Isb | Dsb | Dmb => {
            let base = match mn {
                Isb => 0xD503_30DF,
                Dsb => 0xD503_309F,
                _ => 0xD503_30BF,
            };
            match ops {
                [] if mn == Isb => plain(base | 15 << 8),
                [Operand::Barrier(b)] if *b < 16 => plain(base | (*b as u32) << 8),
                _ => err("expected a barrier option"),
            }
        }
        Svc | Hvc | Smc | Brk => match ops {
            [Operand::Imm(v)] if (0..=0xFFFF).contains(v) => {
                let base = match mn {
                    Svc => 0xD400_0001,
                    Hvc => 0xD400_0002,
                    Smc => 0xD400_0003,
                    _ => 0xD420_0000,
                };
                plain(base | (*v as u32) << 5)
            }
            [Operand::Imm(_)] => err("immediate out of range"),
            _ => err("expected an immediate"),
        },
        Mrs => match ops {
            [t, Operand::SysReg(sr)] => plain(0xD520_0000 | sysreg_field(*sr)? | n(xreg(t)?)),
            _ => err("expected a register and a system register"),
        },
        Msr => match ops {
            [Operand::SysReg(sr), t] => plain(0xD500_0000 | sysreg_field(*sr)? | n(xreg(t)?)),
            [Operand::PState(p), Operand::Imm(v)] => {
                if !(0..16).contains(v) {
                    return err("immediate out of range");
                }
                let (op1, op2) = match p {
                    PState::SpSel => (0, 5),
                    PState::DaifSet => (3, 6),
                    PState::DaifClr => (3, 7),
                };
                plain(0xD500_401F | op1 << 16 | (*v as u32) << 8 | op2 << 5)
            }
            _ => err("expected a system register and a register"),
        },
        Tlbi | Dc | Ic | At => {
            let (code, t) = match ops {
                [Operand::SysOp(c)] => (*c, None),
                [Operand::SysOp(c), t] => (*c, Some(t)),
                _ => return err("expected an operation"),
            };
            let entry = match sysop_entry(code) {
                Some(e) if e.1 == mn => e,
                _ => return err("unknown operation"),
            };
            let rt = match (t, entry.3) {
                (Some(t), true) => n(xreg(t)?),
                (None, false) => 31,
                (None, true) => return err("the operation needs a register"),
                (Some(_), false) => return err("the operation takes no register"),
            };
            plain(0xD508_0000 | (code as u32) << 5 | rt)
        }
        Fmov | Fadd | Fsub | Fmul | Fdiv | Fneg | Fabs | Fsqrt | Fcmp | Fcvt | Scvtf | Ucvtf | Fcvtzs | Fcvtzu => plain(float(mn, ops)?),
    }
}

fn sysreg_field(sr: u16) -> R<u32> {
    if sr >> 14 < 2 {
        return err("not a system register");
    }
    Ok((sr as u32) << 5)
}

fn addsub(mn: Mn, ops: &[Operand]) -> R<u32> {
    let (op, s) = match mn {
        Mn::Add => (0, 0),
        Mn::Adds => (0, 1),
        Mn::Sub => (1, 0),
        _ => (1, 1),
    };
    let head = op << 30 | s << 29;
    match ops {
        [d, a, Operand::Imm(v)] => addsub_imm(head, s, d, a, *v, None),
        [d, a, Operand::Imm(v), Operand::Shift(k, amt)] => addsub_imm(head, s, d, a, *v, Some((*k, *amt))),
        [d, a, m @ Operand::Reg(_)] => addsub_reg(head, s, d, a, m, None),
        [d, a, m @ Operand::Reg(_), Operand::Shift(k, amt)] => addsub_reg(head, s, d, a, m, Some((*k, *amt))),
        [d, a, m @ Operand::Reg(_), Operand::Extend(k, amt)] => addsub_ext(head, s, d, a, m, *k, amt.unwrap_or(0)),
        _ => err("expected registers and an immediate or a register"),
    }
}

fn addsub_imm(head: u32, s: u32, d: &Operand, a: &Operand, v: i64, shift: Option<(ShiftKind, u8)>) -> R<u32> {
    let rd = if s == 1 { zreg(d)? } else { sreg(d)? };
    let rn = sreg(a)?;
    same(rd, rn)?;
    let (imm12, sh) = match shift {
        None if (0..4096).contains(&v) => (v, 0),
        None if v > 0 && v & 0xFFF == 0 && v >> 12 < 4096 => (v >> 12, 1),
        Some((ShiftKind::Lsl, 0)) if (0..4096).contains(&v) => (v, 0),
        Some((ShiftKind::Lsl, 12)) if (0..4096).contains(&v) => (v, 1),
        Some((ShiftKind::Lsl, 0 | 12)) | None => return err("immediate out of range"),
        _ => return err("the shift must be lsl #0 or lsl #12"),
    };
    Ok(sf(rd) << 31 | head | 0x1100_0000 | sh << 22 | (imm12 as u32) << 10 | n(rn) << 5 | n(rd))
}

fn addsub_reg(head: u32, s: u32, d: &Operand, a: &Operand, m: &Operand, shift: Option<(ShiftKind, u8)>) -> R<u32> {
    let (rd, rn) = (reg(d)?, reg(a)?);
    if (s == 0 && rd.is_sp()) || rn.is_sp() {
        let amt = match shift {
            None => 0,
            Some((ShiftKind::Lsl, k)) => k,
            _ => return err("only lsl may follow a register beside sp"),
        };
        let k = if rd.x { ExtendKind::Uxtx } else { ExtendKind::Uxtw };
        return addsub_ext(head, s, d, a, m, k, amt);
    }
    let (rd, rn, rm) = (zreg(d)?, zreg(a)?, zreg(m)?);
    same(rd, rn)?;
    same(rd, rm)?;
    let (k, amt) = shift.unwrap_or((ShiftKind::Lsl, 0));
    if k == ShiftKind::Ror {
        return err("ror is not allowed here");
    }
    amount_ok(rd, amt)?;
    Ok(sf(rd) << 31 | head | 0x0B00_0000 | (k as u32) << 22 | n(rm) << 16 | (amt as u32) << 10 | n(rn) << 5 | n(rd))
}

fn addsub_ext(head: u32, s: u32, d: &Operand, a: &Operand, m: &Operand, k: ExtendKind, amt: u8) -> R<u32> {
    let rd = if s == 1 { zreg(d)? } else { sreg(d)? };
    let rn = sreg(a)?;
    same(rd, rn)?;
    let rm = zreg(m)?;
    let wants_x = rd.x && (k as u32) & 3 == 3;
    if rm.x != wants_x {
        return err(if wants_x { "the extended register must be an x register" } else { "the extended register must be a w register" });
    }
    if amt > 4 {
        return err("extend amount out of range");
    }
    Ok(sf(rd) << 31 | head | 0x0B20_0000 | n(rm) << 16 | (k as u32) << 13 | (amt as u32) << 10 | n(rn) << 5 | n(rd))
}

fn mov(ops: &[Operand]) -> R<u32> {
    match ops {
        [Operand::Reg(d), Operand::Reg(m)] => {
            if d.is_sp() || m.is_sp() {
                addsub(Mn::Add, &[ops[0], ops[1], Operand::Imm(0)])
            } else {
                logical(Mn::Orr, &[ops[0], Operand::Reg(d.zr()), ops[1]])
            }
        }
        [d, Operand::Imm(v)] => {
            let rd = zreg(d)?;
            let u = value_for(rd, *v)?;
            let mask = if rd.x { u64::MAX } else { 0xFFFF_FFFF };
            if let Some((imm16, hw)) = wide(u, rd) {
                return Ok(movw_word(2, rd, imm16, hw));
            }
            if let Some((imm16, hw)) = wide(!u & mask, rd) {
                return Ok(movw_word(0, rd, imm16, hw));
            }
            if let Some((nn, immr, imms)) = bitmask(u, rd.x) {
                if rd.is_zr() {
                    return err("the zero register is not allowed here");
                }
                return Ok(sf(rd) << 31 | 1 << 29 | 0x1200_0000 | nn << 22 | immr << 16 | imms << 10 | 31 << 5 | n(rd));
            }
            err("immediate needs movz and movk")
        }
        _ => err("expected a register and a register or an immediate"),
    }
}

/// The 16-bit chunk and its position when only one chunk of the value is not zero.
fn wide(u: u64, r: Reg) -> Option<(u32, u32)> {
    for hw in 0..(bits(r) / 16) as u32 {
        if u & !(0xFFFFu64 << (16 * hw)) == 0 {
            return Some(((u >> (16 * hw)) as u32 & 0xFFFF, hw));
        }
    }
    None
}

fn movw_word(opc: u32, rd: Reg, imm16: u32, hw: u32) -> u32 {
    sf(rd) << 31 | opc << 29 | 0x1280_0000 | hw << 21 | imm16 << 5 | n(rd)
}

fn movw(mn: Mn, ops: &[Operand]) -> R<u32> {
    let (d, v, s) = match ops {
        [d, Operand::Imm(v)] => (d, *v, 0),
        [d, Operand::Imm(v), Operand::Shift(ShiftKind::Lsl, s)] => (d, *v, *s as i64),
        _ => return err("expected a register, an immediate and an optional lsl"),
    };
    let rd = zreg(d)?;
    if !(0..=0xFFFF).contains(&v) {
        return err("immediate out of range");
    }
    if s % 16 != 0 || s >= bits(rd) {
        return err("the shift must be a multiple of 16 below the register's width");
    }
    let opc = match mn {
        Mn::Movn => 0,
        Mn::Movz => 2,
        _ => 3,
    };
    Ok(movw_word(opc, rd, v as u32, (s / 16) as u32))
}

fn logical(mn: Mn, ops: &[Operand]) -> R<u32> {
    let (opc, inv) = match mn {
        Mn::And => (0, 0),
        Mn::Bic => (0, 1),
        Mn::Orr => (1, 0),
        Mn::Orn => (1, 1),
        Mn::Eor => (2, 0),
        Mn::Eon => (2, 1),
        Mn::Ands => (3, 0),
        _ => (3, 1),
    };
    match ops {
        [d, a, Operand::Imm(v)] => {
            if inv == 1 {
                return err("no immediate form");
            }
            let rd = if opc == 3 { zreg(d)? } else { sreg(d)? };
            let rn = zreg(a)?;
            same(rd, rn)?;
            let (nn, immr, imms) = bitmask(value_for(rd, *v)?, rd.x).ok_or("the immediate is not a bitmask")?;
            Ok(sf(rd) << 31 | opc << 29 | 0x1200_0000 | nn << 22 | immr << 16 | imms << 10 | n(rn) << 5 | n(rd))
        }
        [d, a, m] => logical_reg(opc, inv, d, a, m, ShiftKind::Lsl, 0),
        [d, a, m, Operand::Shift(k, amt)] => logical_reg(opc, inv, d, a, m, *k, *amt),
        _ => err("expected registers and an immediate or a register"),
    }
}

fn logical_reg(opc: u32, inv: u32, d: &Operand, a: &Operand, m: &Operand, k: ShiftKind, amt: u8) -> R<u32> {
    let (rd, rn, rm) = (zreg(d)?, zreg(a)?, zreg(m)?);
    same(rd, rn)?;
    same(rd, rm)?;
    amount_ok(rd, amt)?;
    Ok(sf(rd) << 31 | opc << 29 | 0x0A00_0000 | (k as u32) << 22 | inv << 21 | n(rm) << 16 | (amt as u32) << 10 | n(rn) << 5 | n(rd))
}

fn bitfield(opc: u32, rd: Reg, rn: Reg, immr: u32, imms: u32) -> u32 {
    sf(rd) << 31 | opc << 29 | 0x1300_0000 | sf(rd) << 22 | immr << 16 | imms << 10 | n(rn) << 5 | n(rd)
}

fn extr(rd: Reg, rn: Reg, rm: Reg, lsb: u32) -> u32 {
    sf(rd) << 31 | 0x1380_0000 | sf(rd) << 22 | n(rm) << 16 | lsb << 10 | n(rn) << 5 | n(rd)
}

fn shift(mn: Mn, ops: &[Operand]) -> R<u32> {
    match ops {
        [d, a, m @ Operand::Reg(_)] => {
            let (rd, rn, rm) = (zreg(d)?, zreg(a)?, zreg(m)?);
            same(rd, rn)?;
            same(rd, rm)?;
            let op2 = match mn {
                Mn::Lsl => 0,
                Mn::Lsr => 1,
                Mn::Asr => 2,
                _ => 3,
            };
            Ok(sf(rd) << 31 | 0x1AC0_2000 | n(rm) << 16 | op2 << 10 | n(rn) << 5 | n(rd))
        }
        [d, a, Operand::Imm(s)] => {
            let (rd, rn) = (zreg(d)?, zreg(a)?);
            same(rd, rn)?;
            let size = bits(rd);
            if !(0..size).contains(s) {
                return err("shift amount out of range");
            }
            let (size, s) = (size as u32, *s as u32);
            Ok(match mn {
                Mn::Lsl => bitfield(2, rd, rn, (size - s) % size, size - 1 - s),
                Mn::Lsr => bitfield(2, rd, rn, s, size - 1),
                Mn::Asr => bitfield(0, rd, rn, s, size - 1),
                _ => extr(rd, rn, rn, s),
            })
        }
        _ => err("expected two registers and a register or an immediate"),
    }
}

fn bitfield_op(mn: Mn, ops: &[Operand]) -> R<u32> {
    let (d, a, p, q) = match ops {
        [d, a, Operand::Imm(p), Operand::Imm(q)] => (d, a, *p, *q),
        _ => return err("expected two registers and two immediates"),
    };
    let (rd, rn) = (zreg(d)?, zreg(a)?);
    same(rd, rn)?;
    let size = bits(rd);
    let opc = if matches!(mn, Mn::Sbfm | Mn::Sbfx | Mn::Sbfiz) { 0 } else { 2 };
    let (immr, imms) = match mn {
        Mn::Ubfm | Mn::Sbfm => {
            if !(0..size).contains(&p) || !(0..size).contains(&q) {
                return err("bit position out of range");
            }
            (p, q)
        }
        _ => {
            if !(0..size).contains(&p) || q < 1 || q > size - p {
                return err("bit field out of range");
            }
            if matches!(mn, Mn::Ubfx | Mn::Sbfx) { (p, p + q - 1) } else { ((size - p) % size, q - 1) }
        }
    };
    Ok(bitfield(opc, rd, rn, immr as u32, imms as u32))
}

fn extend_op(mn: Mn, ops: &[Operand]) -> R<u32> {
    let (d, a) = match ops {
        [d, a] => (d, a),
        _ => return err("expected two registers"),
    };
    let rn = wreg(a)?;
    let rd = match mn {
        Mn::Uxtb | Mn::Uxth => wreg(d)?,
        Mn::Sxtw => xreg(d)?,
        _ => zreg(d)?,
    };
    let rn = Reg { x: rd.x, ..rn };
    Ok(match mn {
        Mn::Uxtb => bitfield(2, rd, rn, 0, 7),
        Mn::Uxth => bitfield(2, rd, rn, 0, 15),
        Mn::Sxtb => bitfield(0, rd, rn, 0, 7),
        Mn::Sxth => bitfield(0, rd, rn, 0, 15),
        _ => bitfield(0, rd, rn, 0, 31),
    })
}

fn muldiv(mn: Mn, ops: &[Operand]) -> R<u32> {
    let (d, a, m, ra) = match (mn, ops) {
        (Mn::Madd | Mn::Msub, [d, a, m, ra]) => (d, a, m, Some(ra)),
        (Mn::Madd | Mn::Msub, _) => return err("expected four registers"),
        (_, [d, a, m]) => (d, a, m, None),
        _ => return err("expected three registers"),
    };
    let (rd, rn, rm) = (zreg(d)?, zreg(a)?, zreg(m)?);
    same(rd, rn)?;
    same(rd, rm)?;
    let ra = match ra {
        Some(op) => {
            let r = zreg(op)?;
            same(rd, r)?;
            n(r)
        }
        None => 31,
    };
    Ok(match mn {
        Mn::Madd | Mn::Mul => sf(rd) << 31 | 0x1B00_0000 | n(rm) << 16 | ra << 10 | n(rn) << 5 | n(rd),
        Mn::Msub => sf(rd) << 31 | 0x1B00_8000 | n(rm) << 16 | ra << 10 | n(rn) << 5 | n(rd),
        Mn::Smulh | Mn::Umulh => {
            if !rd.x {
                return err("needs x registers");
            }
            (if mn == Mn::Smulh { 0x9B40_7C00 } else { 0x9BC0_7C00 }) | n(rm) << 16 | n(rn) << 5 | n(rd)
        }
        Mn::Udiv => sf(rd) << 31 | 0x1AC0_0800 | n(rm) << 16 | n(rn) << 5 | n(rd),
        _ => sf(rd) << 31 | 0x1AC0_0C00 | n(rm) << 16 | n(rn) << 5 | n(rd),
    })
}

fn csel_word(op: u32, o2: u32, rd: Reg, rn: Reg, rm: Reg, c: Cond) -> u32 {
    sf(rd) << 31 | op << 30 | 0x1A80_0000 | n(rm) << 16 | (c.0 as u32) << 12 | o2 << 10 | n(rn) << 5 | n(rd)
}

fn csel_op(mn: Mn, ops: &[Operand]) -> R<u32> {
    match (mn, ops) {
        (Mn::Csel | Mn::Csinc | Mn::Csinv | Mn::Csneg, [d, a, m, Operand::Cond(c)]) => {
            let (rd, rn, rm) = (zreg(d)?, zreg(a)?, zreg(m)?);
            same(rd, rn)?;
            same(rd, rm)?;
            let (op, o2) = match mn {
                Mn::Csel => (0, 0),
                Mn::Csinc => (0, 1),
                Mn::Csinv => (1, 0),
                _ => (1, 1),
            };
            Ok(csel_word(op, o2, rd, rn, rm, *c))
        }
        (Mn::Cset | Mn::Csetm, [d, Operand::Cond(c)]) => {
            let rd = zreg(d)?;
            if c.0 >= 14 {
                return err("al and nv are not allowed here");
            }
            let op = (mn == Mn::Csetm) as u32;
            Ok(csel_word(op, 1 - op, rd, rd.zr(), rd.zr(), c.invert()))
        }
        (Mn::Cinc | Mn::Cneg, [d, a, Operand::Cond(c)]) => {
            let (rd, rn) = (zreg(d)?, zreg(a)?);
            same(rd, rn)?;
            if c.0 >= 14 {
                return err("al and nv are not allowed here");
            }
            Ok(csel_word((mn == Mn::Cneg) as u32, 1, rd, rn, rn, c.invert()))
        }
        _ => err("expected registers and a condition"),
    }
}

/// size, opc, V and the log2 of the access size of a single load or store for its data register.
fn ldst_shape(mn: Mn, t: &Operand) -> R<(u32, u32, u32, u32)> {
    use Mn::*;
    let load = matches!(mn, Ldr | Ldur);
    match (mn, t) {
        (Ldr | Str | Ldur | Stur, Operand::Reg(r)) => {
            zreg(t)?;
            Ok(if r.x { (3, load as u32, 0, 3) } else { (2, load as u32, 0, 2) })
        }
        (Ldr | Str | Ldur | Stur, Operand::FReg(f)) => Ok(match f.size {
            FSize::S => (2, load as u32, 1, 2),
            FSize::D => (3, load as u32, 1, 3),
            FSize::Q => (0, 2 + load as u32, 1, 4),
        }),
        (_, Operand::Reg(r)) => {
            zreg(t)?;
            match mn {
                Ldrb | Ldurb | Strb | Sturb | Ldrh | Ldurh | Strh | Sturh => {
                    if r.x {
                        return err("needs a w register");
                    }
                    let size = if matches!(mn, Ldrh | Ldurh | Strh | Sturh) { 1 } else { 0 };
                    let opc = matches!(mn, Ldrb | Ldurb | Ldrh | Ldurh) as u32;
                    Ok((size, opc, 0, size))
                }
                Ldrsb | Ldursb => Ok((0, if r.x { 2 } else { 3 }, 0, 0)),
                Ldrsh | Ldursh => Ok((1, if r.x { 2 } else { 3 }, 0, 1)),
                _ => {
                    if !r.x {
                        return err("needs an x register");
                    }
                    Ok((2, 2, 0, 2))
                }
            }
        }
        (_, Operand::FReg(_)) => err("needs a general register"),
        _ => err("expected a register"),
    }
}

fn base(m: &Mem) -> R<u32> {
    if !m.base.x || m.base.is_zr() {
        return err("the base must be an x register or sp");
    }
    Ok(m.base.n as u32)
}

fn ldst(mn: Mn, ops: &[Operand]) -> R<Encoded> {
    use Mn::*;
    let unscaled = matches!(mn, Ldur | Stur | Ldurb | Sturb | Ldurh | Sturh | Ldursb | Ldursh | Ldursw);
    let (t, m) = match ops {
        [t, m] => (t, m),
        _ => return err("expected a register and a memory operand"),
    };
    let (size, opc, v, log2) = ldst_shape(mn, t)?;
    let (rt, int_rt) = match t {
        Operand::Reg(r) => (n(*r), Some(r.n)),
        Operand::FReg(f) => (f.n as u32, None),
        _ => unreachable!(),
    };
    let mem = match m {
        Operand::Rel(off) => {
            if !matches!(mn, Ldr | Ldrsw) {
                return err("no literal form");
            }
            let lopc = match t {
                _ if mn == Ldrsw => 2,
                Operand::Reg(r) => r.x as u32,
                Operand::FReg(f) => match f.size {
                    FSize::S => 0,
                    FSize::D => 1,
                    FSize::Q => 2,
                },
                _ => unreachable!(),
            };
            return Ok(Encoded { word: lopc << 30 | 0x1800_0000 | v << 26 | rel_field(*off, 19)? << 5 | rt, rel: Some(RelKind::B19) });
        }
        Operand::Mem(mem) => mem,
        _ => return err("expected a memory operand"),
    };
    let rn = base(mem)?;
    let head = size << 30 | v << 26 | opc << 22;
    match mem.index {
        Index::Off(off) => {
            if !unscaled && off >= 0 && off & ((1 << log2) - 1) == 0 && off >> log2 < 4096 {
                return plain(head | 0x3900_0000 | ((off >> log2) as u32) << 10 | rn << 5 | rt);
            }
            if !(-256..256).contains(&off) {
                return err("offset out of range");
            }
            plain(head | 0x3800_0000 | (off as u32 & 0x1FF) << 12 | rn << 5 | rt)
        }
        Index::Pre(off) | Index::Post(off) => {
            if unscaled {
                return err("no writeback form");
            }
            if !(-256..256).contains(&off) {
                return err("offset out of range");
            }
            if int_rt.is_some_and(|r| r as u32 == rn && r != 31) {
                return err("writeback to the loaded or stored register");
            }
            let mode = if matches!(mem.index, Index::Pre(_)) { 3 } else { 1 };
            plain(head | 0x3800_0000 | (off as u32 & 0x1FF) << 12 | mode << 10 | rn << 5 | rt)
        }
        Index::Reg(r, k, amt) => {
            if unscaled {
                return err("no register offset form");
            }
            if r.is_sp() {
                return err("sp is not allowed here");
            }
            let fits = if r.x { matches!(k, ExtendKind::Uxtx | ExtendKind::Sxtx) } else { matches!(k, ExtendKind::Uxtw | ExtendKind::Sxtw) };
            if !fits {
                return err("the index register does not fit the extend");
            }
            let s = match amt {
                None => 0,
                Some(a) if a as u32 == log2 => 1,
                Some(0) => 0,
                _ => return err("the index shift must be 0 or the access size"),
            };
            plain(head | 0x3820_0800 | (r.n as u32) << 16 | (k as u32) << 13 | s << 12 | rn << 5 | rt)
        }
    }
}

fn ldstp(mn: Mn, ops: &[Operand]) -> R<u32> {
    let l = (mn == Mn::Ldp) as u32;
    let (a, b, m) = match ops {
        [a, b, Operand::Mem(m)] => (a, b, m),
        _ => return err("expected two registers and a memory operand"),
    };
    let (opc, v, log2, ta, tb) = match (a, b) {
        (Operand::Reg(_), Operand::Reg(_)) => {
            let (x, y) = (zreg(a)?, zreg(b)?);
            same(x, y)?;
            let (opc, log2) = if x.x { (2, 3) } else { (0, 2) };
            (opc, 0, log2, n(x), n(y))
        }
        (Operand::FReg(x), Operand::FReg(y)) => {
            if x.size != y.size {
                return err("registers of different sizes");
            }
            let (opc, log2) = match x.size {
                FSize::S => (0, 2),
                FSize::D => (1, 3),
                FSize::Q => (2, 4),
            };
            (opc, 1, log2, x.n as u32, y.n as u32)
        }
        _ => return err("expected two registers of one kind"),
    };
    if l == 1 && ta == tb {
        return err("ldp loads one register twice");
    }
    let rn = base(m)?;
    let (mode, off) = match m.index {
        Index::Off(o) => (2, o),
        Index::Pre(o) => (3, o),
        Index::Post(o) => (1, o),
        Index::Reg(..) => return err("no register offset form"),
    };
    if off & ((1 << log2) - 1) != 0 {
        return err("offset not a multiple of the access size");
    }
    let i = off >> log2;
    if !(-64..64).contains(&i) {
        return err("offset out of range");
    }
    if mode != 2 && v == 0 && rn != 31 && (ta == rn || tb == rn) {
        return err("writeback to the loaded or stored register");
    }
    Ok(opc << 30 | 0x2800_0000 | v << 26 | mode << 23 | l << 22 | (i as u32 & 0x7F) << 15 | tb << 10 | rn << 5 | ta)
}

fn exclusive(mn: Mn, ops: &[Operand]) -> R<u32> {
    use Mn::*;
    let (fixed, o2, l, o0, status): (Option<u32>, u32, u32, u32, bool) = match mn {
        Ldxr => (None, 0, 1, 0, false),
        Ldaxr => (None, 0, 1, 1, false),
        Stxr => (None, 0, 0, 0, true),
        Stlxr => (None, 0, 0, 1, true),
        Ldxrb => (Some(0), 0, 1, 0, false),
        Ldaxrb => (Some(0), 0, 1, 1, false),
        Stxrb => (Some(0), 0, 0, 0, true),
        Stlxrb => (Some(0), 0, 0, 1, true),
        Ldxrh => (Some(1), 0, 1, 0, false),
        Ldaxrh => (Some(1), 0, 1, 1, false),
        Stxrh => (Some(1), 0, 0, 0, true),
        Stlxrh => (Some(1), 0, 0, 1, true),
        Ldar => (None, 1, 1, 1, false),
        Stlr => (None, 1, 0, 1, false),
        Ldarb => (Some(0), 1, 1, 1, false),
        Stlrb => (Some(0), 1, 0, 1, false),
        Ldarh => (Some(1), 1, 1, 1, false),
        _ => (Some(1), 1, 0, 1, false),
    };
    let (s, t, m) = match (status, ops) {
        (true, [s, t, m]) => (Some(s), t, m),
        (false, [t, m]) => (None, t, m),
        (true, _) => return err("expected a status register, a register and a memory operand"),
        (false, _) => return err("expected a register and a memory operand"),
    };
    let rt = zreg(t)?;
    let size = match fixed {
        Some(z) => {
            if rt.x {
                return err("needs a w register");
            }
            z
        }
        None => 2 + sf(rt),
    };
    let rn = match m {
        Operand::Mem(mem @ Mem { index: Index::Off(0), .. }) => base(mem)?,
        _ => return err("only a base register is allowed here"),
    };
    let rs = match s {
        Some(op) => {
            let r = wreg(op)?;
            if r.n == rt.n || (n(r) == rn && rn != 31) {
                return err("the status register must differ from the others");
            }
            n(r)
        }
        None => 31,
    };
    Ok(size << 30 | 0x0800_0000 | o2 << 23 | l << 22 | rs << 16 | o0 << 15 | 0x7C00 | rn << 5 | n(rt))
}

/// The number and type field (0 for s, 1 for d) of a scalar floating-point register.
fn fsd(op: &Operand) -> R<(u32, u32)> {
    match op {
        Operand::FReg(f) if f.size == FSize::S => Ok((f.n as u32, 0)),
        Operand::FReg(f) if f.size == FSize::D => Ok((f.n as u32, 1)),
        Operand::FReg(_) => err("needs an s or d register"),
        _ => err("expected a floating-point register"),
    }
}

fn float(mn: Mn, ops: &[Operand]) -> R<u32> {
    use Mn::*;
    match (mn, ops) {
        (Fmov, [a @ Operand::FReg(_), b @ Operand::FReg(_)]) => {
            let ((d, t), (s, u)) = (fsd(a)?, fsd(b)?);
            if t != u {
                return err("registers of different sizes");
            }
            Ok(0x1E20_4000 | t << 22 | s << 5 | d)
        }
        (Fmov, [r @ Operand::Reg(_), f]) => {
            let (rd, (s, t)) = (zreg(r)?, fsd(f)?);
            if sf(rd) != t {
                return err("registers of different sizes");
            }
            Ok(if rd.x { 0x9E66_0000 } else { 0x1E26_0000 } | s << 5 | n(rd))
        }
        (Fmov, [f, r @ Operand::Reg(_)]) => {
            let ((d, t), rn) = (fsd(f)?, zreg(r)?);
            if sf(rn) != t {
                return err("registers of different sizes");
            }
            Ok(if rn.x { 0x9E67_0000 } else { 0x1E27_0000 } | n(rn) << 5 | d)
        }
        (Fadd | Fsub | Fmul | Fdiv, [a, b, c]) => {
            let ((d, t), (x, u), (y, v)) = (fsd(a)?, fsd(b)?, fsd(c)?);
            if t != u || t != v {
                return err("registers of different sizes");
            }
            let opcode = match mn {
                Fmul => 0,
                Fdiv => 1,
                Fadd => 2,
                _ => 3,
            };
            Ok(0x1E20_0800 | t << 22 | y << 16 | opcode << 12 | x << 5 | d)
        }
        (Fneg | Fabs | Fsqrt | Fcvt, [a, b]) => {
            let ((d, t), (s, u)) = (fsd(a)?, fsd(b)?);
            if mn == Fcvt {
                if t == u {
                    return err("fcvt converts between s and d");
                }
                return Ok(0x1E22_4000 | u << 22 | t << 15 | s << 5 | d);
            }
            if t != u {
                return err("registers of different sizes");
            }
            let opc = match mn {
                Fabs => 1,
                Fneg => 2,
                _ => 3,
            };
            Ok(0x1E20_4000 | t << 22 | opc << 15 | s << 5 | d)
        }
        (Fcmp, [a, Operand::Imm(v)]) => {
            let (x, t) = fsd(a)?;
            if *v != 0 {
                return err("fcmp compares only with #0.0");
            }
            Ok(0x1E20_2008 | t << 22 | x << 5)
        }
        (Fcmp, [a, b]) => {
            let ((x, t), (y, u)) = (fsd(a)?, fsd(b)?);
            if t != u {
                return err("registers of different sizes");
            }
            Ok(0x1E20_2000 | t << 22 | y << 16 | x << 5)
        }
        (Scvtf | Ucvtf, [f, r]) => {
            let ((d, t), rn) = (fsd(f)?, zreg(r)?);
            Ok(sf(rn) << 31 | 0x1E22_0000 | t << 22 | ((mn == Ucvtf) as u32) << 16 | n(rn) << 5 | d)
        }
        (Fcvtzs | Fcvtzu, [r, f]) => {
            let (rd, (s, t)) = (zreg(r)?, fsd(f)?);
            Ok(sf(rd) << 31 | 0x1E38_0000 | t << 22 | ((mn == Fcvtzu) as u32) << 16 | s << 5 | n(rd))
        }
        _ => err("unsupported operand combination"),
    }
}
