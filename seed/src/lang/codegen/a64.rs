//! The AArch64 emitter: the accumulator is x0, the second register x1, x2 to x7 and x16, x17 are scratch, x29 the frame pointer, and every push takes a 16-byte slot of the stack (ADR 0130). Between operations of straight-line code the emitter keeps the top of the machine in registers: a push held back, the accumulator in x1, an f64 in d0 or d1, a popped left operand still on the stack; at every label, jump, call and operation that knows only the plain shape it settles into x0 and x1 (ADR 0145).

use super::{Emitter, FixKind, Fixup, R, Sym};
use crate::a64::{Cond, Encoded, Mem, Mn, Operand, RelKind, Reg, ShiftKind, encode, patch, text};
use crate::asm;
use crate::lang::ast::{BinOp, Space, UnOp};
use crate::lang::types::*;

const fn x(n: u8) -> Operand {
    Operand::Reg(Reg::x(n))
}

const fn w(n: u8) -> Operand {
    Operand::Reg(Reg::w(n))
}

const X0: Operand = x(0);
const X1: Operand = x(1);
const X2: Operand = x(2);
const X3: Operand = x(3);
const X4: Operand = x(4);
const X5: Operand = x(5);
const X16: Operand = x(16);
const X17: Operand = x(17);
const W0: Operand = w(0);
const W4: Operand = w(4);
const SP: Operand = Operand::Reg(Reg::SP);
const XZR: Operand = Operand::Reg(Reg::XZR);
const WZR: Operand = Operand::Reg(Reg::WZR);
const D0: Operand = Operand::FReg(crate::a64::FReg::d(0));
const S0: Operand = Operand::FReg(crate::a64::FReg::s(0));
/// The frame pointer.
const FP: Reg = Reg::x(29);
/// `dmb ish`, `dmb oshld` and `dmb oshst`.
const ISH: u8 = 11;
const OSHLD: u8 = 1;
const OSHST: u8 = 2;
/// The system registers of the floating-point flags and rounding mode.
const FPSR: u16 = crate::a64::sysreg(3, 3, 4, 4, 1);
const FPCR: u16 = crate::a64::sysreg(3, 3, 4, 4, 0);
/// `brk` immediates: a division by zero.
const BRK_DIVIDE: i64 = 0xD1;

fn imm(v: i64) -> Operand {
    Operand::Imm(v)
}

fn mem(m: Mem) -> Operand {
    Operand::Mem(m)
}

const fn d(n: u8) -> Operand {
    Operand::FReg(crate::a64::FReg::d(n))
}

const fn s(n: u8) -> Operand {
    Operand::FReg(crate::a64::FReg::s(n))
}

/// Where a value of the stack machine lies between two operations (ADR 0145): nowhere, in x0 or x1, as an f64 in d0 or d1, or, for the accumulator, on top of the machine stack.
#[derive(Clone, Copy, PartialEq, Debug)]
enum At {
    None,
    X(u8),
    D(u8),
    Top,
}

fn in_reg(a: At) -> bool {
    matches!(a, At::X(_) | At::D(_))
}

fn is_f64(ty: &Type) -> bool {
    ty.float_kind() == Some(FloatKind::F64)
}

pub(super) struct A64 {
    code: Vec<u8>,
    listing: String,
    fixups: Vec<Fixup>,
    labels: Vec<Option<usize>>,
    /// Branches to labels: the word's position, its field and the label.
    label_refs: Vec<(usize, RelKind, usize)>,
    /// Sandbox mode (ADR 0017): the static indices of `sys_low`, `sys_high` and `sys_trap`.
    sandbox: Option<[usize; 3]>,
    trap: Option<usize>,
    /// The static index of `sys_index` (ADR 0057).
    index_slot: usize,
    /// Index checks: the label of the block, the length, the line and the register that holds the index.
    index_sites: Vec<(usize, u64, u32, u8)>,
    index_blob: usize,
    /// The accumulator, the second value and a push held back (ADR 0145).
    acc: At,
    sec: At,
    pend: At,
}

impl A64 {
    pub(super) fn new(sandbox: Option<[usize; 3]>, index_slot: usize) -> A64 {
        A64 {
            code: Vec::new(),
            listing: String::new(),
            fixups: Vec::new(),
            labels: Vec::new(),
            label_refs: Vec::new(),
            sandbox,
            trap: None,
            index_slot,
            index_sites: Vec::new(),
            index_blob: 0,
            acc: At::None,
            sec: At::None,
            pend: At::None,
        }
    }

    /// Forgets the registers at the start of a procedure or stub.
    fn reset(&mut self) {
        self.acc = At::None;
        self.sec = At::None;
        self.pend = At::None;
    }

    /// Writes a held-back value as a push from its x or d register.
    fn spill(&mut self, a: At) -> R<()> {
        match a {
            At::X(r) => self.push_reg(x(r)),
            At::D(r) => self.push_reg(d(r)),
            _ => Err("internal error: nothing to push".to_string()),
        }
    }

    /// Moves a live second value into x1.
    fn sec_to_x1(&mut self) -> R<()> {
        match self.sec {
            At::X(0) => {
                self.ins(Mn::Mov, &[X1, X0])?;
            }
            At::D(r) => {
                self.ins(Mn::Fmov, &[X1, d(r)])?;
            }
            _ => {}
        }
        if self.sec != At::None {
            self.sec = At::X(1);
        }
        Ok(())
    }

    /// Brings the machine into its plain shape: no push held back, the accumulator in x0 and a live second value in x1.
    fn settle(&mut self) -> R<()> {
        if self.pend != At::None {
            self.spill(self.pend)?;
            self.pend = At::None;
        }
        if self.acc == At::Top {
            self.sec_to_x1()?;
            self.pop_reg(X0)?;
            self.acc = At::X(0);
        }
        if self.acc == At::X(1) && self.sec == At::X(0) {
            self.ins(Mn::Mov, &[X16, X0])?;
            self.ins(Mn::Mov, &[X0, X1])?;
            self.ins(Mn::Mov, &[X1, X16])?;
        } else if self.acc == At::X(1) {
            self.ins(Mn::Mov, &[X0, X1])?;
            self.sec_to_x1()?;
        } else {
            self.sec_to_x1()?;
            if let At::D(r) = self.acc {
                self.ins(Mn::Fmov, &[X0, d(r)])?;
            }
        }
        self.acc = At::X(0);
        if self.sec != At::None {
            self.sec = At::X(1);
        }
        Ok(())
    }

    /// The register a value that replaces the accumulator goes to: the one a held-back push leaves free, else x0.
    fn leaf(&mut self) -> R<u8> {
        if self.sec != At::None || self.acc == At::Top {
            self.settle()?;
        }
        Ok(match self.pend {
            At::X(p) | At::D(p) => 1 - p,
            _ => 0,
        })
    }

    /// Settles for an operation that knows only the plain shape; afterwards the second value is dead.
    fn plain(&mut self) -> R<()> {
        self.settle()?;
        self.sec = At::None;
        Ok(())
    }

    /// The accumulator in an x register, settled when it lies nowhere or on the stack and moved out of its d register.
    fn acc_x(&mut self) -> R<u8> {
        if !in_reg(self.acc) {
            self.settle()?;
        }
        match self.acc {
            At::D(r) => {
                self.ins(Mn::Fmov, &[x(r), d(r)])?;
                self.acc = At::X(r);
                Ok(r)
            }
            At::X(r) => Ok(r),
            _ => Err("internal error: no accumulator".to_string()),
        }
    }

    /// The accumulator as an f64 in a d register.
    fn acc_d(&mut self) -> R<u8> {
        if !in_reg(self.acc) {
            self.settle()?;
        }
        match self.acc {
            At::X(r) => {
                self.ins(Mn::Fmov, &[d(r), x(r)])?;
                self.acc = At::D(r);
                Ok(r)
            }
            At::D(r) => Ok(r),
            _ => Err("internal error: no accumulator".to_string()),
        }
    }

    /// The registers of the left and the right operand of a binary operator, x registers or with `f64` d registers: the right one is the second value, the left one the accumulator, popped into the other register when it lies on the stack.
    fn operands(&mut self, f64: bool) -> R<(u8, u8)> {
        if self.pend != At::None || !(in_reg(self.acc) || self.acc == At::Top) || !in_reg(self.sec) {
            self.settle()?;
            self.sec = At::X(1);
        }
        let r = match (self.sec, f64) {
            (At::X(r), true) => {
                self.ins(Mn::Fmov, &[d(r), x(r)])?;
                r
            }
            (At::D(r), false) => {
                self.ins(Mn::Fmov, &[x(r), d(r)])?;
                r
            }
            (At::X(r) | At::D(r), _) => r,
            _ => return Err("internal error: no second value".to_string()),
        };
        let l = match (self.acc, f64) {
            (At::Top, _) => {
                self.pop_reg(if f64 { d(1 - r) } else { x(1 - r) })?;
                1 - r
            }
            (At::X(l), true) => {
                self.ins(Mn::Fmov, &[d(l), x(l)])?;
                l
            }
            (At::D(l), false) => {
                self.ins(Mn::Fmov, &[x(l), d(l)])?;
                l
            }
            (At::X(l) | At::D(l), _) => l,
            _ => return Err("internal error: no accumulator".to_string()),
        };
        self.sec = At::None;
        Ok((l, r))
    }

    fn ins(&mut self, mn: Mn, ops: &[Operand]) -> R<Encoded> {
        let at = self.code.len();
        let enc = encode(mn, ops, &mut self.code).map_err(|e| format!("internal error: {}", e))?;
        self.listing.push_str(&format!("{:08X}  {}\n", at, text(mn, ops)));
        Ok(enc)
    }

    /// A branch whose target field refers to a label.
    fn branch(&mut self, mn: Mn, ops: &[Operand], label: usize) -> R<()> {
        let at = self.code.len();
        let enc = self.ins(mn, ops)?;
        let kind = enc.rel.ok_or("internal error: no branch field")?;
        self.label_refs.push((at, kind, label));
        Ok(())
    }

    fn bcond(&mut self, c: Cond, label: usize) -> R<()> {
        self.branch(Mn::Bcond(c), &[Operand::Rel(0)], label)
    }

    /// `adrp` and `add` put a symbol's address into a register.
    fn addr_into(&mut self, r: Operand, sym: Sym) -> R<()> {
        let at = self.code.len();
        self.ins(Mn::Adrp, &[r, Operand::Rel(0)])?;
        self.fixups.push(Fixup { pos: at, kind: FixKind::A64(RelKind::Adrp), sym, addend: 0 });
        self.ins(Mn::Add, &[r, r, imm(0)])?;
        self.fixups.push(Fixup { pos: at + 4, kind: FixKind::A64Lo12, sym, addend: 0 });
        Ok(())
    }

    /// Loads a static slot's word into a register.
    fn load_slot(&mut self, r: Operand, slot: usize) -> R<()> {
        self.addr_into(r, Sym::Static(slot))?;
        let Operand::Reg(reg) = r else { return Err("internal error: not a register".to_string()) };
        self.ins(Mn::Ldr, &[r, mem(Mem::at(reg))]).map(|_| ())
    }

    /// Puts a 64-bit constant into an x register: `movz`, `movn` or `orr` alone when one fits, else `movz` or `movn` and `movk` for every other chunk.
    fn mov_imm(&mut self, r: Operand, v: u64) -> R<()> {
        let chunks: Vec<u64> = (0..4).map(|i| v >> (16 * i) & 0xFFFF).collect();
        let zeros = chunks.iter().filter(|&&c| c == 0).count();
        let ones = chunks.iter().filter(|&&c| c == 0xFFFF).count();
        if zeros >= 3 || ones >= 3 || crate::a64::bitmask(v, true).is_some() {
            return self.ins(Mn::Mov, &[r, imm(v as i64)]).map(|_| ());
        }
        let negative = ones > zeros;
        let fill = if negative { 0xFFFF } else { 0 };
        let mut first = true;
        for (i, &c) in chunks.iter().enumerate() {
            if c == fill {
                continue;
            }
            let v = imm(if first && negative { !c & 0xFFFF } else { c } as i64);
            let mn = if !first { Mn::Movk } else if negative { Mn::Movn } else { Mn::Movz };
            if i == 0 {
                self.ins(mn, &[r, v])?;
            } else {
                self.ins(mn, &[r, v, Operand::Shift(ShiftKind::Lsl, 16 * i as u8)])?;
            }
            first = false;
        }
        Ok(())
    }

    /// `rd = rn + v`, with `sub` for negative values and x17 when the value needs more than two immediates.
    fn add_const(&mut self, rd: Operand, rn: Operand, v: i64) -> R<()> {
        let (mn, a) = if v < 0 { (Mn::Sub, v.unsigned_abs()) } else { (Mn::Add, v as u64) };
        if a < 4096 {
            if a == 0 && rd == rn {
                return Ok(());
            }
            return self.ins(mn, &[rd, rn, imm(a as i64)]).map(|_| ());
        }
        if a < 1 << 24 {
            self.ins(mn, &[rd, rn, imm((a >> 12) as i64), Operand::Shift(ShiftKind::Lsl, 12)])?;
            if a & 0xFFF != 0 {
                self.ins(mn, &[rd, rd, imm((a & 0xFFF) as i64)])?;
            }
            return Ok(());
        }
        self.mov_imm(X17, a)?;
        self.ins(mn, &[rd, rn, X17]).map(|_| ())
    }

    /// A frame slot as a memory operand: the frame pointer with the offset when it fits the unscaled form, else x16 holding the address.
    fn frame_mem(&mut self, disp: i64) -> R<Mem> {
        if (-256..256).contains(&disp) {
            return Ok(Mem::off(FP, disp));
        }
        self.add_const(X16, x(29), disp)?;
        Ok(Mem::at(Reg::x(16)))
    }

    fn cmp_imm(&mut self, r: Operand, v: u64) -> R<()> {
        if v < 4096 {
            return self.ins(Mn::Cmp, &[r, imm(v as i64)]).map(|_| ());
        }
        self.mov_imm(X17, v)?;
        self.ins(Mn::Cmp, &[r, X17]).map(|_| ())
    }

    fn push_reg(&mut self, r: Operand) -> R<()> {
        self.ins(Mn::Str, &[r, mem(Mem::pre(Reg::SP, -16))]).map(|_| ())
    }

    fn pop_reg(&mut self, r: Operand) -> R<()> {
        self.ins(Mn::Ldr, &[r, mem(Mem::post(Reg::SP, 16))]).map(|_| ())
    }

    /// Loads the value of type `ty` from `m` into register `r`, extended to 64 bits.
    fn load_mem(&mut self, m: Mem, ty: &Type, r: u8) -> R<()> {
        let (xr, wr) = (x(r), w(r));
        match (ty.width(), ty.plain()) {
            (_, Type::Union(_)) => return Err("internal error: a union loaded as a value".to_string()),
            (1, Type::Int(IntKind::I8)) => {
                self.ins(Mn::Ldrsb, &[xr, mem(m)])?;
            }
            (1, _) => {
                self.ins(Mn::Ldrb, &[wr, mem(m)])?;
            }
            (2, Type::Int(IntKind::I16)) => {
                self.ins(Mn::Ldrsh, &[xr, mem(m)])?;
            }
            (2, Type::Int(IntKind::U16Be)) => {
                self.ins(Mn::Ldrh, &[wr, mem(m)])?;
                self.ins(Mn::Rev16, &[wr, wr])?;
            }
            (4, Type::Int(IntKind::U32Be)) => {
                self.ins(Mn::Ldr, &[wr, mem(m)])?;
                self.ins(Mn::Rev, &[wr, wr])?;
            }
            (2, _) => {
                self.ins(Mn::Ldrh, &[wr, mem(m)])?;
            }
            (4, Type::Int(IntKind::I32)) => {
                self.ins(Mn::Ldrsw, &[xr, mem(m)])?;
            }
            (4, _) => {
                self.ins(Mn::Ldr, &[wr, mem(m)])?;
            }
            _ => {
                self.ins(Mn::Ldr, &[xr, mem(m)])?;
            }
        }
        Ok(())
    }

    fn trap_label(&mut self) -> usize {
        match self.trap {
            Some(l) => l,
            None => {
                let l = self.new_label();
                self.trap = Some(l);
                l
            }
        }
    }

    /// Sandbox: jumps to the trap unless `[xr, xr + len)` lies in `[sys_low, sys_high)`; `len` is a width or, with `None`, the count in x2.
    fn check_bounds(&mut self, len: Option<u64>, r: u8) -> R<()> {
        let Some([low, high, _]) = self.sandbox else { return Ok(()) };
        let trap = self.trap_label();
        self.load_slot(X16, low)?;
        self.ins(Mn::Cmp, &[x(r), X16])?;
        self.bcond(Cond::LO, trap)?;
        self.load_slot(X16, high)?;
        match len {
            Some(n) => self.add_const(X16, X16, -(n as i64))?,
            None => {
                self.ins(Mn::Subs, &[X16, X16, X2])?;
                self.bcond(Cond::LO, trap)?;
            }
        }
        self.ins(Mn::Cmp, &[x(r), X16])?;
        self.bcond(Cond::HI, trap)
    }

    /// Sandbox: the word at x0 lies in the program and on an 8-byte boundary.
    fn check_word(&mut self) -> R<()> {
        if self.sandbox.is_none() {
            return Ok(());
        }
        self.check_bounds(Some(8), 0)?;
        let trap = self.trap_label();
        self.ins(Mn::Tst, &[X0, imm(7)])?;
        self.bcond(Cond::NE, trap)
    }

    /// Writes zero to the x2 bytes from x3, eight at a time and the rest by byte; clobbers x2 and x3.
    fn zero_bytes(&mut self) -> R<()> {
        let bytes = self.new_label();
        let byte = self.new_label();
        let done = self.new_label();
        let words = self.new_label();
        self.ins(Mn::Cmp, &[X2, imm(8)])?;
        self.bcond(Cond::LO, bytes)?;
        self.bind(words);
        self.ins(Mn::Str, &[XZR, mem(Mem::post(Reg::x(3), 8))])?;
        self.ins(Mn::Sub, &[X2, X2, imm(8)])?;
        self.ins(Mn::Cmp, &[X2, imm(8)])?;
        self.bcond(Cond::HS, words)?;
        self.bind(bytes);
        self.branch(Mn::Cbz, &[X2, Operand::Rel(0)], done)?;
        self.bind(byte);
        self.ins(Mn::Strb, &[WZR, mem(Mem::post(Reg::x(3), 1))])?;
        self.ins(Mn::Subs, &[X2, X2, imm(1)])?;
        self.bcond(Cond::NE, byte)?;
        self.bind(done);
        Ok(())
    }

    /// Copies x2 bytes from x1 to x3 forward, eight at a time and the rest by byte, or with `fill` stores x4; clobbers x1 to x4.
    fn move_bytes(&mut self, fill: bool) -> R<()> {
        let bytes = self.new_label();
        let byte = self.new_label();
        let done = self.new_label();
        let words = self.new_label();
        self.ins(Mn::Cmp, &[X2, imm(8)])?;
        self.bcond(Cond::LO, bytes)?;
        self.bind(words);
        if !fill {
            self.ins(Mn::Ldr, &[X4, mem(Mem::post(Reg::x(1), 8))])?;
        }
        self.ins(Mn::Str, &[X4, mem(Mem::post(Reg::x(3), 8))])?;
        self.ins(Mn::Sub, &[X2, X2, imm(8)])?;
        self.ins(Mn::Cmp, &[X2, imm(8)])?;
        self.bcond(Cond::HS, words)?;
        self.bind(bytes);
        self.branch(Mn::Cbz, &[X2, Operand::Rel(0)], done)?;
        self.bind(byte);
        if !fill {
            self.ins(Mn::Ldrb, &[W4, mem(Mem::post(Reg::x(1), 1))])?;
        }
        self.ins(Mn::Strb, &[W4, mem(Mem::post(Reg::x(3), 1))])?;
        self.ins(Mn::Subs, &[X2, X2, imm(1)])?;
        self.bcond(Cond::NE, byte)?;
        self.bind(done);
        Ok(())
    }

    /// Exchanges the rounding modes 1 and 2 in x0, between the order of `float.rounding` and FPCR's.
    fn swap_rounding(&mut self) -> R<()> {
        self.ins(Mn::Eor, &[X16, X0, X0, Operand::Shift(ShiftKind::Lsr, 1)])?;
        self.ins(Mn::And, &[X16, X16, imm(1)])?;
        self.ins(Mn::Orr, &[X16, X16, X16, Operand::Shift(ShiftKind::Lsl, 1)])?;
        self.ins(Mn::Eor, &[X0, X0, X16]).map(|_| ())
    }

    fn fp_out(&mut self, f: FloatKind) -> R<()> {
        match f {
            FloatKind::F64 => self.ins(Mn::Fmov, &[X0, D0])?,
            FloatKind::F32 => self.ins(Mn::Fmov, &[W0, S0])?,
        };
        Ok(())
    }

    /// Clamps register `r` to at most `hi` (and at least `lo` for signed kinds) with `cmp` and `csel`.
    fn clamp(&mut self, lo: Option<i64>, hi: u64, signed: bool, r: u8) -> R<()> {
        let xr = x(r);
        self.mov_imm(X16, hi)?;
        self.ins(Mn::Cmp, &[xr, X16])?;
        self.ins(Mn::Csel, &[xr, xr, X16, Operand::Cond(if signed { Cond::LE } else { Cond::LS })])?;
        if let Some(lo) = lo {
            self.mov_imm(X16, lo as u64)?;
            self.ins(Mn::Cmp, &[xr, X16])?;
            self.ins(Mn::Csel, &[xr, xr, X16, Operand::Cond(Cond::GE)])?;
        }
        Ok(())
    }

    /// Truncates register `r` to a narrow integer type and extends it again.
    fn normalize_reg(&mut self, ty: &Type, r: u8) -> R<()> {
        let (xr, wr) = (x(r), w(r));
        match ty.plain() {
            Type::Int(IntKind::U8) => {
                self.ins(Mn::Uxtb, &[wr, wr])?;
            }
            Type::Int(IntKind::U16) => {
                self.ins(Mn::Uxth, &[wr, wr])?;
            }
            Type::Int(IntKind::U32) => {
                self.ins(Mn::Mov, &[wr, wr])?;
            }
            Type::Int(IntKind::I32) => {
                self.ins(Mn::Sxtw, &[xr, wr])?;
            }
            Type::Int(IntKind::I8) => {
                self.ins(Mn::Sxtb, &[xr, wr])?;
            }
            Type::Int(IntKind::I16) => {
                self.ins(Mn::Sxth, &[xr, wr])?;
            }
            _ => {}
        }
        Ok(())
    }
}

impl Emitter for A64 {
    fn pos(&self) -> usize {
        self.code.len()
    }

    fn note(&mut self, line: &str) {
        self.listing.push_str(line);
    }

    fn new_label(&mut self) -> usize {
        self.labels.push(None);
        self.labels.len() - 1
    }

    fn bind(&mut self, label: usize) {
        self.labels[label] = Some(self.code.len());
    }

    fn join(&mut self, label: usize) -> R<()> {
        self.settle()?;
        self.bind(label);
        Ok(())
    }

    fn jump(&mut self, label: usize) -> R<()> {
        self.settle()?;
        self.branch(Mn::B, &[Operand::Rel(0)], label)
    }

    fn branch_zero(&mut self, label: usize) -> R<()> {
        self.settle()?;
        self.branch(Mn::Cbz, &[W0, Operand::Rel(0)], label)
    }

    fn branch_nonzero(&mut self, label: usize) -> R<()> {
        self.settle()?;
        self.branch(Mn::Cbnz, &[W0, Operand::Rel(0)], label)
    }

    fn resolve_labels(&mut self) -> R<()> {
        for (pos, kind, label) in std::mem::take(&mut self.label_refs) {
            let target = self.labels[label].ok_or("internal error: unbound label")?;
            let word = u32::from_le_bytes(self.code[pos..pos + 4].try_into().unwrap());
            let word = patch(word, kind, target as i64 - pos as i64).map_err(|e| format!("internal error: {}", e))?;
            self.code[pos..pos + 4].copy_from_slice(&word.to_le_bytes());
        }
        self.labels.clear();
        Ok(())
    }

    fn take(&mut self) -> (Vec<u8>, String, Vec<Fixup>) {
        (std::mem::take(&mut self.code), std::mem::take(&mut self.listing), std::mem::take(&mut self.fixups))
    }

    /// Assembles the body at its offset in the code, so that `align` counts from the image's code start (the vector table, ADR 0134).
    fn asm_proc(&mut self, body: &str, label: &str, is_extern: &dyn Fn(&str) -> bool, sym_of: &dyn Fn(&str) -> R<Sym>) -> R<()> {
        self.reset();
        let base = self.code.len();
        let a = asm::assemble_a64(body, label, base as i64, is_extern)?;
        self.code.extend_from_slice(&a.bytes);
        for line in a.listing.lines() {
            self.listing.push_str(&format!("          {}\n", line));
        }
        for f in a.fixups {
            let sym = sym_of(&f.symbol)?;
            let kind = match f.kind {
                asm::FixupKind::A64(k) => FixKind::A64(k),
                asm::FixupKind::Abs => FixKind::Abs { size: f.size },
                asm::FixupKind::Rel { .. } => return Err("internal error: an x86 fixup in AArch64 code".to_string()),
            };
            self.fixups.push(Fixup { pos: base + f.pos, kind, sym, addend: f.addend });
        }
        Ok(())
    }

    /// Keeps the loader's x0, zeroes bss and stack by a qword count that `patch_entry` fills in, takes the stack and calls kmain with x0 as its argument (ADR 0132).
    fn entry_boot(&mut self, kmain: usize) -> R<()> {
        self.reset();
        let x19 = x(19);
        self.ins(Mn::Mov, &[x19, X0])?;
        self.addr_into(X0, Sym::BssStart)?;
        self.ins(Mn::Movz, &[X1, imm(0)])?;
        self.ins(Mn::Movk, &[X1, imm(0), Operand::Shift(ShiftKind::Lsl, 16)])?;
        let again = self.new_label();
        let done = self.new_label();
        self.branch(Mn::Cbz, &[X1, Operand::Rel(0)], done)?;
        self.bind(again);
        self.ins(Mn::Str, &[XZR, mem(Mem::post(Reg::x(0), 8))])?;
        self.ins(Mn::Subs, &[X1, X1, imm(1)])?;
        self.bcond(Cond::NE, again)?;
        self.bind(done);
        self.addr_into(X2, Sym::StackTop)?;
        self.ins(Mn::Mov, &[SP, X2])?;
        self.push_reg(x19)?;
        self.call(kmain)?;
        let halt = self.new_label();
        self.bind(halt);
        self.ins(Mn::Wfi, &[])?;
        self.jump(halt)?;
        self.resolve_labels()
    }

    /// Saves the frame pointer and the link register, calls kmain with 0 as its argument and returns its result.
    fn entry_host(&mut self, kmain: Option<usize>) -> R<()> {
        self.reset();
        self.ins(Mn::Stp, &[x(29), x(30), mem(Mem::pre(Reg::SP, -16))])?;
        self.ins(Mn::Mov, &[x(29), SP])?;
        match kmain {
            Some(entry) => {
                self.push_reg(XZR)?;
                self.call(entry)?;
                self.ins(Mn::Add, &[SP, SP, imm(16)])?;
            }
            None => self.mov_imm(X0, 0)?,
        }
        self.ins(Mn::Ldp, &[x(29), x(30), mem(Mem::post(Reg::SP, 16))])?;
        self.ins(Mn::Ret, &[])?;
        Ok(())
    }

    /// The boot stub starts with `mov x19, x0`, `adrp`, `add`, then `movz x1` and `movk x1, lsl #16`, whose immediates take the qword count of bss and stack.
    fn patch_entry(&self, blob: &mut [u8], bss_size: u64) -> R<()> {
        let word = |b: &[u8], at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        if blob.len() < 20 || word(blob, 0) != 0xAA00_03F3 || word(blob, 12) != 0xD280_0001 || word(blob, 16) != 0xF2A0_0001 {
            return Err("internal error: unexpected entry stub shape".to_string());
        }
        let qwords = bss_size.div_ceil(8);
        if qwords > u32::MAX as u64 {
            return Err("bss too large".to_string());
        }
        for (at, part) in [(12, qwords & 0xFFFF), (16, qwords >> 16)] {
            let w = word(blob, at) | (part as u32) << 5;
            blob[at..at + 4].copy_from_slice(&w.to_le_bytes());
        }
        Ok(())
    }

    fn stub(&mut self, _idx: usize, _vector: u8) -> R<()> {
        Err("internal error: interrupt handlers are x86-64 only".to_string())
    }

    fn prologue(&mut self, frame: i64) -> R<()> {
        self.reset();
        self.ins(Mn::Stp, &[x(29), x(30), mem(Mem::pre(Reg::SP, -16))])?;
        self.ins(Mn::Mov, &[x(29), SP])?;
        if frame > 0 {
            self.add_const(SP, SP, -frame)?;
        }
        Ok(())
    }

    fn epilogue(&mut self) -> R<()> {
        self.settle()?;
        self.ins(Mn::Mov, &[SP, x(29)])?;
        self.ins(Mn::Ldp, &[x(29), x(30), mem(Mem::post(Reg::SP, 16))])?;
        self.ins(Mn::Ret, &[])?;
        if let (Some(trap), Some([_, _, slot])) = (self.trap.take(), self.sandbox) {
            self.bind(trap);
            self.load_slot(X16, slot)?;
            self.ins(Mn::Blr, &[X16])?;
        }
        if !self.index_sites.is_empty() {
            let sites = std::mem::take(&mut self.index_sites);
            let tail = self.new_label();
            for (label, n, line, r) in &sites {
                self.bind(*label);
                if *r != 0 {
                    self.ins(Mn::Mov, &[X0, x(*r)])?;
                }
                self.mov_imm(X1, *line as u64)?;
                self.mov_imm(X2, *n)?;
                self.jump(tail)?;
            }
            self.bind(tail);
            self.push_reg(X0)?;
            self.push_reg(X2)?;
            self.push_reg(X1)?;
            self.addr_into(X0, Sym::Blob(self.index_blob))?;
            self.push_reg(X0)?;
            self.load_slot(X16, self.index_slot)?;
            self.ins(Mn::Blr, &[X16])?;
        }
        self.reset();
        Ok(())
    }

    fn param_disp(&self, i: usize, count: usize) -> i64 {
        16 + 16 * (count - 1 - i) as i64
    }

    fn imm(&mut self, v: u64) -> R<()> {
        let r = self.leaf()?;
        self.mov_imm(x(r), v)?;
        self.acc = At::X(r);
        Ok(())
    }

    fn addr_sym(&mut self, sym: Sym) -> R<()> {
        let r = self.leaf()?;
        self.addr_into(x(r), sym)?;
        self.acc = At::X(r);
        Ok(())
    }

    fn addr_frame(&mut self, disp: i64) -> R<()> {
        let r = self.leaf()?;
        self.add_const(x(r), x(29), disp)?;
        self.acc = At::X(r);
        Ok(())
    }

    /// An f64 goes into a d register.
    fn load_frame(&mut self, disp: i64, ty: &Type) -> R<()> {
        let r = self.leaf()?;
        let m = self.frame_mem(disp)?;
        if is_f64(ty) {
            self.ins(Mn::Ldr, &[d(r), mem(m)])?;
            self.acc = At::D(r);
        } else {
            self.load_mem(m, ty, r)?;
            self.acc = At::X(r);
        }
        Ok(())
    }

    /// The accumulator is dead afterwards, as the lowering never reads it after a store.
    fn store_frame(&mut self, disp: i64) -> R<()> {
        if !in_reg(self.acc) {
            self.settle()?;
        }
        let v = match self.acc {
            At::D(r) => d(r),
            At::X(r) => x(r),
            _ => return Err("internal error: no accumulator".to_string()),
        };
        let m = self.frame_mem(disp)?;
        self.ins(Mn::Str, &[v, mem(m)])?;
        self.acc = At::None;
        Ok(())
    }

    fn zero_frame(&mut self, disp: i64, size: u64, word: bool) -> R<()> {
        self.plain()?;
        if word {
            let m = self.frame_mem(disp)?;
            return self.ins(Mn::Str, &[XZR, mem(m)]).map(|_| ());
        }
        self.add_const(X3, x(29), disp)?;
        self.mov_imm(X2, size)?;
        self.zero_bytes()
    }

    /// Holds the push back while the accumulator lies in a register; a live second value forces a real push, which leaves x1 alone.
    fn push(&mut self) -> R<()> {
        if self.sec != At::None {
            self.settle()?;
            self.push_reg(X0)?;
        } else {
            match (self.pend, self.acc) {
                (At::None, At::X(_) | At::D(_)) => self.pend = self.acc,
                (At::None, At::Top) => {}
                (At::X(_) | At::D(_), At::X(_) | At::D(_)) => {
                    self.spill(self.pend)?;
                    self.pend = self.acc;
                }
                _ => {
                    self.settle()?;
                    self.push_reg(X0)?;
                }
            }
        }
        self.acc = At::None;
        Ok(())
    }

    fn pop_second(&mut self) -> R<()> {
        if self.sec == At::None {
            match (self.pend, self.acc) {
                (At::X(_) | At::D(_), At::None | At::X(_) | At::D(_)) => {
                    self.sec = self.pend;
                    self.pend = At::None;
                    return Ok(());
                }
                (At::None, At::X(r) | At::D(r)) => {
                    self.pop_reg(x(1 - r))?;
                    self.sec = At::X(1 - r);
                    return Ok(());
                }
                _ => {}
            }
        }
        self.settle()?;
        self.pop_reg(X1)?;
        self.sec = At::X(1);
        Ok(())
    }

    /// The left operand stays on the stack until the operator pops it into the register it needs.
    fn pop_left(&mut self) -> R<()> {
        if self.sec == At::None {
            match (self.pend, self.acc) {
                (At::X(_) | At::D(_), At::X(_) | At::D(_)) => {
                    self.sec = self.acc;
                    self.acc = self.pend;
                    self.pend = At::None;
                    return Ok(());
                }
                (At::None, At::X(_) | At::D(_)) => {
                    self.sec = self.acc;
                    self.acc = At::Top;
                    return Ok(());
                }
                _ => {}
            }
        }
        self.settle()?;
        self.sec = At::X(0);
        self.acc = At::Top;
        Ok(())
    }

    /// Loads from the address in the accumulator's register, an f64 into the d register of the same number; an `mmio@` load is followed by `dmb oshld`, so later reads of memory see what the device wrote before.
    fn load(&mut self, space: Space, ty: &Type) -> R<()> {
        if space == Space::Port {
            return Err("internal error: port@ on aarch64".to_string());
        }
        let r = self.acc_x()?;
        let m = Mem::at(Reg::x(r));
        if is_f64(ty) && space != Space::Mmio {
            self.ins(Mn::Ldr, &[d(r), mem(m)])?;
            self.acc = At::D(r);
            return Ok(());
        }
        self.load_mem(m, ty, r)?;
        if space == Space::Mmio {
            self.ins(Mn::Dmb, &[Operand::Barrier(OSHLD)])?;
        }
        Ok(())
    }

    /// Stores the accumulator to the address in the second value's register; an `mmio@` store is preceded by `dmb oshst`, so the device sees what was written to memory before. The accumulator is dead afterwards.
    fn store(&mut self, space: Space, ty: &Type) -> R<()> {
        if matches!(ty.plain(), Type::Union(_)) {
            return Err("internal error: a union stored as a value".to_string());
        }
        if space == Space::Port {
            return Err("internal error: port@ on aarch64".to_string());
        }
        let be = matches!(ty.plain(), Type::Int(IntKind::U16Be | IntKind::U32Be));
        let fits = match self.acc {
            At::X(_) => true,
            At::D(_) => ty.width() == 8 && !be,
            _ => false,
        };
        if self.pend != At::None || !fits || !matches!(self.sec, At::X(_)) {
            self.settle()?;
            self.sec = At::X(1);
        }
        let (At::X(a) | At::D(a), At::X(b)) = (self.acc, self.sec) else {
            return Err("internal error: no value to store".to_string());
        };
        if space == Space::Mmio {
            self.ins(Mn::Dmb, &[Operand::Barrier(OSHST)])?;
        }
        match ty.plain() {
            Type::Int(IntKind::U16Be) => {
                self.ins(Mn::Rev16, &[w(a), w(a)])?;
            }
            Type::Int(IntKind::U32Be) => {
                self.ins(Mn::Rev, &[w(a), w(a)])?;
            }
            _ => {}
        }
        let m = mem(Mem::at(Reg::x(b)));
        match (ty.width(), self.acc) {
            (_, At::D(_)) => self.ins(Mn::Str, &[d(a), m])?,
            (1, _) => self.ins(Mn::Strb, &[w(a), m])?,
            (2, _) => self.ins(Mn::Strh, &[w(a), m])?,
            (4, _) => self.ins(Mn::Str, &[w(a), m])?,
            _ => self.ins(Mn::Str, &[x(a), m])?,
        };
        self.acc = At::None;
        self.sec = At::None;
        Ok(())
    }

    fn add_imm(&mut self, v: i64) -> R<()> {
        let r = self.acc_x()?;
        self.add_const(x(r), x(r), v)
    }

    fn scale(&mut self, size: u64) -> R<()> {
        let r = self.acc_x()?;
        if size.is_power_of_two() {
            return self.ins(Mn::Lsl, &[x(r), x(r), imm(size.trailing_zeros() as i64)]).map(|_| ());
        }
        self.mov_imm(X16, size)?;
        self.ins(Mn::Mul, &[x(r), x(r), X16]).map(|_| ())
    }

    fn add_second(&mut self) -> R<()> {
        self.binary(BinOp::Add, false)
    }

    fn unary(&mut self, op: UnOp) -> R<()> {
        let r = self.acc_x()?;
        match op {
            UnOp::Neg => self.ins(Mn::Neg, &[x(r), x(r)])?,
            UnOp::BitNot => self.ins(Mn::Mvn, &[x(r), x(r)])?,
            UnOp::Not => self.ins(Mn::Eor, &[w(r), w(r), imm(1)])?,
        };
        Ok(())
    }

    /// Emits nothing, and leaves the registers alone, for types that need no truncation.
    fn normalize(&mut self, ty: &Type) -> R<()> {
        if !matches!(ty.plain(), Type::Int(IntKind::U8 | IntKind::U16 | IntKind::U32 | IntKind::I32 | IntKind::I8 | IntKind::I16)) {
            return Ok(());
        }
        let r = self.acc_x()?;
        self.normalize_reg(ty, r)
    }

    /// Integer operators into x0; a division by zero reaches `brk #0xD1`, as x86 raises its divide error.
    fn binary(&mut self, op: BinOp, signed: bool) -> R<()> {
        let (l, r) = self.operands(false)?;
        let (xl, xr) = (x(l), x(r));
        self.acc = At::X(0);
        match op {
            BinOp::Add => self.ins(Mn::Add, &[X0, xl, xr])?,
            BinOp::Sub => self.ins(Mn::Sub, &[X0, xl, xr])?,
            BinOp::Mul => self.ins(Mn::Mul, &[X0, xl, xr])?,
            BinOp::Div | BinOp::Rem => {
                let ok = self.new_label();
                self.branch(Mn::Cbnz, &[xr, Operand::Rel(0)], ok)?;
                self.ins(Mn::Brk, &[imm(BRK_DIVIDE)])?;
                self.bind(ok);
                let div = if signed { Mn::Sdiv } else { Mn::Udiv };
                if op == BinOp::Div {
                    self.ins(div, &[X0, xl, xr])?
                } else {
                    self.ins(div, &[X2, xl, xr])?;
                    self.ins(Mn::Msub, &[X0, X2, xr, xl])?
                }
            }
            BinOp::Shl => self.ins(Mn::Lsl, &[X0, xl, xr])?,
            BinOp::Shr => self.ins(if signed { Mn::Asr } else { Mn::Lsr }, &[X0, xl, xr])?,
            BinOp::BitAnd => self.ins(Mn::And, &[X0, xl, xr])?,
            BinOp::BitOr => self.ins(Mn::Orr, &[X0, xl, xr])?,
            BinOp::BitXor => self.ins(Mn::Eor, &[X0, xl, xr])?,
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                self.ins(Mn::Cmp, &[xl, xr])?;
                let c = match (op, signed) {
                    (BinOp::Eq, _) => Cond::EQ,
                    (BinOp::Ne, _) => Cond::NE,
                    (BinOp::Lt, true) => Cond::LT,
                    (BinOp::Lt, false) => Cond::LO,
                    (BinOp::Le, true) => Cond::LE,
                    (BinOp::Le, false) => Cond::LS,
                    (BinOp::Gt, true) => Cond::GT,
                    (BinOp::Gt, false) => Cond::HI,
                    (BinOp::Ge, true) => Cond::GE,
                    (BinOp::Ge, false) => Cond::HS,
                    _ => unreachable!(),
                };
                self.ins(Mn::Cset, &[X0, Operand::Cond(c)])?
            }
            BinOp::And | BinOp::Or => return Err("internal error: a logical operator as a binary one".to_string()),
        };
        Ok(())
    }

    /// Unary minus of a floating-point value flips its sign bit (ADR 0111): `fneg` in a d register, `eor` in an x or w register.
    fn float_neg(&mut self, f: FloatKind) -> R<()> {
        if f == FloatKind::F64 && matches!(self.acc, At::D(_)) {
            let At::D(r) = self.acc else { unreachable!() };
            return self.ins(Mn::Fneg, &[d(r), d(r)]).map(|_| ());
        }
        let r = self.acc_x()?;
        match f {
            FloatKind::F64 => self.ins(Mn::Eor, &[x(r), x(r), imm(i64::MIN)])?,
            FloatKind::F32 => self.ins(Mn::Eor, &[w(r), w(r), imm(0x8000_0000)])?,
        };
        Ok(())
    }

    /// An arithmetic operator or a comparison of floating-point values, the left one the accumulator and the right one the second value; an f64 result stays in d0, an f32 one goes to x0, and an unordered pair makes every comparison but `!=` false.
    fn float_binary(&mut self, op: BinOp, f: FloatKind) -> R<()> {
        let (a, l, r) = match f {
            FloatKind::F64 => {
                let (l, r) = self.operands(true)?;
                (D0, d(l), d(r))
            }
            FloatKind::F32 => {
                let (l, r) = self.operands(false)?;
                self.ins(Mn::Fmov, &[s(l), w(l)])?;
                self.ins(Mn::Fmov, &[s(r), w(r)])?;
                (S0, s(l), s(r))
            }
        };
        let arith = match op {
            BinOp::Add => Some(Mn::Fadd),
            BinOp::Sub => Some(Mn::Fsub),
            BinOp::Mul => Some(Mn::Fmul),
            BinOp::Div => Some(Mn::Fdiv),
            _ => None,
        };
        if let Some(mn) = arith {
            self.ins(mn, &[a, l, r])?;
            if f == FloatKind::F64 {
                self.acc = At::D(0);
                return Ok(());
            }
            self.acc = At::X(0);
            return self.fp_out(f);
        }
        self.acc = At::X(0);
        self.ins(Mn::Fcmp, &[l, r])?;
        let c = match op {
            BinOp::Eq => Cond::EQ,
            BinOp::Ne => Cond::NE,
            BinOp::Lt => Cond::MI,
            BinOp::Le => Cond::LS,
            BinOp::Gt => Cond::GT,
            _ => Cond::GE,
        };
        self.ins(Mn::Cset, &[X0, Operand::Cond(c)]).map(|_| ())
    }

    /// `as` from or to floating point in the accumulator's register: `scvtf` and `ucvtf` round to nearest-even, `fcvtzs` and `fcvtzu` truncate and saturate with NaN as 0, and narrower kinds are clamped; an f64 result stays in its d register.
    fn float_convert(&mut self, from: &Type, to: &Type) -> R<()> {
        match (from.float_kind(), to.float_kind()) {
            (Some(a), Some(b)) => {
                if a == b {
                    return Ok(());
                }
                if a == FloatKind::F32 {
                    let r = self.acc_x()?;
                    self.ins(Mn::Fmov, &[s(r), w(r)])?;
                    self.ins(Mn::Fcvt, &[d(r), s(r)])?;
                    self.acc = At::D(r);
                    return Ok(());
                }
                let r = self.acc_d()?;
                self.ins(Mn::Fcvt, &[s(r), d(r)])?;
                self.ins(Mn::Fmov, &[w(r), s(r)])?;
                self.acc = At::X(r);
                Ok(())
            }
            (None, Some(b)) => {
                let r = self.acc_x()?;
                let cvt = if from.int_kind() == Some(IntKind::U64) { Mn::Ucvtf } else { Mn::Scvtf };
                if b == FloatKind::F64 {
                    self.ins(cvt, &[d(r), x(r)])?;
                    self.acc = At::D(r);
                    return Ok(());
                }
                self.ins(cvt, &[s(r), x(r)])?;
                self.ins(Mn::Fmov, &[w(r), s(r)]).map(|_| ())
            }
            (Some(a), None) => {
                let k = to.int_kind().map(IntKind::view).unwrap_or(IntKind::U64);
                let (r, src) = if a == FloatKind::F64 {
                    let r = self.acc_d()?;
                    (r, d(r))
                } else {
                    let r = self.acc_x()?;
                    self.ins(Mn::Fmov, &[s(r), w(r)])?;
                    (r, s(r))
                };
                let signed = k.signed();
                self.ins(if signed { Mn::Fcvtzs } else { Mn::Fcvtzu }, &[x(r), src])?;
                self.acc = At::X(r);
                match k {
                    IntKind::U8 => self.clamp(None, 255, false, r)?,
                    IntKind::U16 => self.clamp(None, 65535, false, r)?,
                    IntKind::U32 => self.clamp(None, 0xFFFF_FFFF, false, r)?,
                    IntKind::I32 => self.clamp(Some(i32::MIN as i64), i32::MAX as u64, true, r)?,
                    IntKind::I8 => self.clamp(Some(i8::MIN as i64), i8::MAX as u64, true, r)?,
                    IntKind::I16 => self.clamp(Some(i16::MIN as i64), i16::MAX as u64, true, r)?,
                    _ => {}
                }
                self.normalize_reg(to, r)
            }
            (None, None) => self.normalize(to),
        }
    }

    fn float_sqrt(&mut self, f: FloatKind) -> R<()> {
        if f == FloatKind::F64 {
            let r = self.acc_d()?;
            return self.ins(Mn::Fsqrt, &[d(r), d(r)]).map(|_| ());
        }
        let r = self.acc_x()?;
        self.ins(Mn::Fmov, &[s(r), w(r)])?;
        self.ins(Mn::Fsqrt, &[s(r), s(r)])?;
        self.ins(Mn::Fmov, &[w(r), s(r)]).map(|_| ())
    }

    /// The flags of FPSR in the bit order of MXCSR (1 invalid, 2 denormal, 4 divide by zero, 8 overflow, 16 underflow, 32 inexact) and the rounding mode of FPCR in MXCSR's order.
    fn float_env(&mut self, name: &str) -> R<()> {
        self.plain()?;
        match name {
            "flags" => {
                self.ins(Mn::Mrs, &[X0, Operand::SysReg(FPSR)])?;
                self.ins(Mn::And, &[X16, X0, imm(1)])?;
                self.ins(Mn::Lsr, &[X17, X0, imm(6)])?;
                self.ins(Mn::And, &[X17, X17, imm(2)])?;
                self.ins(Mn::Orr, &[X16, X16, X17])?;
                self.ins(Mn::Lsl, &[X17, X0, imm(1)])?;
                self.ins(Mn::And, &[X17, X17, imm(0x3C)])?;
                self.ins(Mn::Orr, &[X0, X16, X17]).map(|_| ())
            }
            "rounding" => {
                self.ins(Mn::Mrs, &[X0, Operand::SysReg(FPCR)])?;
                self.ins(Mn::Ubfx, &[X0, X0, imm(22), imm(2)])?;
                self.swap_rounding()
            }
            "clear_flags" => {
                self.ins(Mn::Mrs, &[X16, Operand::SysReg(FPSR)])?;
                self.ins(Mn::Mov, &[X17, imm(0x9F)])?;
                self.ins(Mn::Bic, &[X16, X16, X17])?;
                self.ins(Mn::Msr, &[Operand::SysReg(FPSR), X16]).map(|_| ())
            }
            _ => {
                self.ins(Mn::And, &[X0, X0, imm(3)])?;
                self.swap_rounding()?;
                self.ins(Mn::Mrs, &[X16, Operand::SysReg(FPCR)])?;
                self.ins(Mn::And, &[X16, X16, imm(!0xC0_0000)])?;
                self.ins(Mn::Orr, &[X16, X16, X0, Operand::Shift(ShiftKind::Lsl, 22)])?;
                self.ins(Mn::Msr, &[Operand::SysReg(FPCR), X16]).map(|_| ())
            }
        }
    }

    fn call(&mut self, proc_idx: usize) -> R<()> {
        self.plain()?;
        let at = self.code.len();
        self.ins(Mn::Bl, &[Operand::Rel(0)])?;
        self.fixups.push(Fixup { pos: at, kind: FixKind::A64(RelKind::B26), sym: Sym::Proc(proc_idx), addend: 0 });
        Ok(())
    }

    fn call_value(&mut self) -> R<()> {
        self.plain()?;
        self.ins(Mn::Blr, &[X0]).map(|_| ())
    }

    fn drop_args(&mut self, n: usize) -> R<()> {
        self.plain()?;
        self.add_const(SP, SP, 16 * n as i64)
    }

    fn for_test(&mut self, counter: i64, limit: i64, signed: bool, end: usize) -> R<()> {
        self.plain()?;
        let m = self.frame_mem(counter)?;
        self.ins(Mn::Ldr, &[X0, mem(m)])?;
        let m = self.frame_mem(limit)?;
        self.ins(Mn::Ldr, &[X1, mem(m)])?;
        self.ins(Mn::Cmp, &[X0, X1])?;
        self.bcond(if signed { Cond::GE } else { Cond::HS }, end)
    }

    fn for_step(&mut self, counter: i64) -> R<()> {
        self.plain()?;
        let m = self.frame_mem(counter)?;
        self.ins(Mn::Ldr, &[X0, mem(m)])?;
        self.ins(Mn::Add, &[X0, X0, imm(1)])?;
        self.ins(Mn::Str, &[X0, mem(m)]).map(|_| ())
    }

    /// `ldr x0, [low]; ldr x1, [high]; cmp x0, x1` and `b.ge`/`b.hs` to `end`, or `b.gt`/`b.hi` with `inclusive`; without it `sub x1, x1, #1` stored back to `high`.
    fn for_range_test(&mut self, low: i64, high: i64, signed: bool, inclusive: bool, end: usize) -> R<()> {
        self.plain()?;
        let m = self.frame_mem(low)?;
        self.ins(Mn::Ldr, &[X0, mem(m)])?;
        let m = self.frame_mem(high)?;
        self.ins(Mn::Ldr, &[X1, mem(m)])?;
        self.ins(Mn::Cmp, &[X0, X1])?;
        let c = match (signed, inclusive) {
            (true, false) => Cond::GE,
            (true, true) => Cond::GT,
            (false, false) => Cond::HS,
            (false, true) => Cond::HI,
        };
        self.bcond(c, end)?;
        if !inclusive {
            self.ins(Mn::Sub, &[X1, X1, imm(1)])?;
            let m = self.frame_mem(high)?;
            self.ins(Mn::Str, &[X1, mem(m)])?;
        }
        Ok(())
    }

    /// The counter in x0, the bound in x1, their distance in x1, `cmp` with the step and `b.lo` to `end`, then the counter moved by the step and stored back.
    fn for_range_step(&mut self, counter: i64, bound: i64, step: u64, down: bool, end: usize) -> R<()> {
        self.plain()?;
        let m = self.frame_mem(counter)?;
        self.ins(Mn::Ldr, &[X0, mem(m)])?;
        let m = self.frame_mem(bound)?;
        self.ins(Mn::Ldr, &[X1, mem(m)])?;
        if down {
            self.ins(Mn::Sub, &[X1, X0, X1])?;
        } else {
            self.ins(Mn::Sub, &[X1, X1, X0])?;
        }
        self.cmp_imm(X1, step)?;
        self.bcond(Cond::LO, end)?;
        let by = if down { (step as i64).wrapping_neg() } else { step as i64 };
        self.add_const(X0, X0, by)?;
        let m = self.frame_mem(counter)?;
        self.ins(Mn::Str, &[X0, mem(m)]).map(|_| ())
    }

    fn case_eq(&mut self, v: u64, label: usize) -> R<()> {
        self.plain()?;
        self.cmp_imm(X0, v)?;
        self.bcond(Cond::EQ, label)
    }

    /// x16 holds the accumulator minus `lo`, compared with `width`, and `b.lo`.
    fn case_range(&mut self, lo: u64, width: u64, label: usize) -> R<()> {
        self.plain()?;
        let r = if lo == 0 {
            X0
        } else {
            self.add_const(X16, X0, (lo as i64).wrapping_neg())?;
            X16
        };
        self.cmp_imm(r, width)?;
        self.bcond(Cond::LO, label)
    }

    fn branch_tag(&mut self, tag: i64, equal: bool, label: usize) -> R<()> {
        self.plain()?;
        self.ins(Mn::Ldr, &[X16, mem(Mem::at(Reg::x(0)))])?;
        self.cmp_imm(X16, tag as u64)?;
        self.bcond(if equal { Cond::EQ } else { Cond::NE }, label)
    }

    fn is_tag(&mut self, tag: i64) -> R<()> {
        self.plain()?;
        self.ins(Mn::Ldr, &[X16, mem(Mem::at(Reg::x(0)))])?;
        self.cmp_imm(X16, tag as u64)?;
        self.ins(Mn::Cset, &[X0, Operand::Cond(Cond::EQ)]).map(|_| ())
    }

    fn load_payload(&mut self) -> R<()> {
        self.plain()?;
        self.ins(Mn::Ldr, &[X0, mem(Mem::off(Reg::x(0), 8))]).map(|_| ())
    }

    /// The accumulator to the payload word at the second value's address, which stays for the tag's store.
    fn store_payload(&mut self) -> R<()> {
        if self.pend != At::None || !in_reg(self.acc) || !matches!(self.sec, At::X(_)) {
            self.settle()?;
            self.sec = At::X(1);
        }
        let (At::X(a) | At::D(a), At::X(b)) = (self.acc, self.sec) else {
            return Err("internal error: no payload to store".to_string());
        };
        let v = if matches!(self.acc, At::D(_)) { d(a) } else { x(a) };
        self.ins(Mn::Str, &[v, mem(Mem::off(Reg::x(b), 8))])?;
        self.acc = At::None;
        Ok(())
    }

    fn store_tag(&mut self, tag: i64) -> R<()> {
        if self.pend != At::None || !matches!(self.sec, At::X(_)) {
            self.settle()?;
            self.sec = At::X(1);
        }
        let At::X(b) = self.sec else { return Err("internal error: no union to tag".to_string()) };
        self.mov_imm(X16, tag as u64)?;
        self.ins(Mn::Str, &[X16, mem(Mem::at(Reg::x(b)))])?;
        self.sec = At::None;
        Ok(())
    }

    fn check_addr(&mut self, width: u64) -> R<()> {
        if self.sandbox.is_none() {
            return Ok(());
        }
        let r = self.acc_x()?;
        self.check_bounds(Some(width), r)
    }

    /// Index check, with the index in the accumulator's register: `cmp` with the length and `b.hs` to a block of its own after the epilogue, or `b.hi` when the index may equal the length.
    fn check_index(&mut self, n: u64, line: u32, blob: usize, end_ok: bool) -> R<()> {
        let r = self.acc_x()?;
        self.cmp_imm(x(r), n)?;
        let label = self.new_label();
        self.index_sites.push((label, n, line, r));
        self.index_blob = blob;
        self.bcond(if end_ok { Cond::HI } else { Cond::HS }, label)
    }

    fn arena_used(&mut self, counter: usize) -> R<()> {
        self.plain()?;
        self.load_slot(X0, counter)
    }

    /// x1 points at the counter, x2 holds the used count; the new elements are zeroed from x3 and their address returned.
    fn arena_new(&mut self, counter: usize, elems: usize, count: u64, size: i64) -> R<()> {
        self.plain()?;
        let full = self.new_label();
        let done = self.new_label();
        self.addr_into(X1, Sym::Static(counter))?;
        self.ins(Mn::Ldr, &[X2, mem(Mem::at(Reg::x(1)))])?;
        self.mov_imm(X3, count)?;
        self.ins(Mn::Sub, &[X3, X3, X2])?;
        self.ins(Mn::Cmp, &[X0, X3])?;
        self.bcond(Cond::HI, full)?;
        self.ins(Mn::Add, &[X4, X2, X0])?;
        self.ins(Mn::Str, &[X4, mem(Mem::at(Reg::x(1)))])?;
        self.mov_imm(X5, size as u64)?;
        self.ins(Mn::Mul, &[X4, X2, X5])?;
        self.ins(Mn::Mul, &[X2, X0, X5])?;
        self.addr_into(X3, Sym::Static(elems))?;
        self.ins(Mn::Add, &[X3, X3, X4])?;
        self.ins(Mn::Mov, &[X0, X3])?;
        self.zero_bytes()?;
        self.jump(done)?;
        self.bind(full);
        self.mov_imm(X0, 0)?;
        self.bind(done);
        Ok(())
    }

    fn zero_static(&mut self, slot: usize, size: u64) -> R<()> {
        self.plain()?;
        self.addr_into(X3, Sym::Static(slot))?;
        self.mov_imm(X2, size)?;
        self.zero_bytes()
    }

    fn zero_static_word(&mut self, slot: usize) -> R<()> {
        self.plain()?;
        self.addr_into(X16, Sym::Static(slot))?;
        self.ins(Mn::Str, &[XZR, mem(Mem::at(Reg::x(16)))]).map(|_| ())
    }

    fn atomic_load(&mut self) -> R<()> {
        self.plain()?;
        self.check_word()?;
        self.ins(Mn::Ldar, &[X0, mem(Mem::at(Reg::x(0)))]).map(|_| ())
    }

    /// An exclusive loop with the pointer and the expected value pushed and the new value in x0; a failed comparison clears the monitor, and `dmb ish` orders it like x86's locked instruction.
    fn atomic_cas(&mut self) -> R<()> {
        self.plain()?;
        let again = self.new_label();
        let fail = self.new_label();
        let done = self.new_label();
        self.ins(Mn::Mov, &[X2, X0])?;
        self.pop_reg(X1)?;
        self.pop_reg(X0)?;
        self.check_word()?;
        self.bind(again);
        self.ins(Mn::Ldxr, &[X3, mem(Mem::at(Reg::x(0)))])?;
        self.ins(Mn::Cmp, &[X3, X1])?;
        self.bcond(Cond::NE, fail)?;
        self.ins(Mn::Stlxr, &[W4, X2, mem(Mem::at(Reg::x(0)))])?;
        self.branch(Mn::Cbnz, &[W4, Operand::Rel(0)], again)?;
        self.ins(Mn::Dmb, &[Operand::Barrier(ISH)])?;
        self.mov_imm(X0, 1)?;
        self.jump(done)?;
        self.bind(fail);
        self.ins(Mn::Clrex, &[])?;
        self.ins(Mn::Dmb, &[Operand::Barrier(ISH)])?;
        self.mov_imm(X0, 0)?;
        self.bind(done);
        Ok(())
    }

    /// `stlr` and `dmb ish` for store, an exclusive loop for swap and add, with the pointer pushed and the value in x0.
    fn atomic_rmw(&mut self, name: &str) -> R<()> {
        self.plain()?;
        self.ins(Mn::Mov, &[X1, X0])?;
        self.pop_reg(X0)?;
        self.check_word()?;
        if name == "store" {
            self.ins(Mn::Stlr, &[X1, mem(Mem::at(Reg::x(0)))])?;
            return self.ins(Mn::Dmb, &[Operand::Barrier(ISH)]).map(|_| ());
        }
        let again = self.new_label();
        self.bind(again);
        self.ins(Mn::Ldxr, &[X2, mem(Mem::at(Reg::x(0)))])?;
        let value = if name == "add" {
            self.ins(Mn::Add, &[X3, X2, X1])?;
            X3
        } else {
            X1
        };
        self.ins(Mn::Stlxr, &[W4, value, mem(Mem::at(Reg::x(0)))])?;
        self.branch(Mn::Cbnz, &[W4, Operand::Rel(0)], again)?;
        self.ins(Mn::Dmb, &[Operand::Barrier(ISH)])?;
        self.ins(Mn::Mov, &[X0, X2]).map(|_| ())
    }

    /// `hlt` waits with `wfi`, `cli` and `sti` mask and unmask IRQ and FIQ, `pause` is `yield`.
    fn cpu(&mut self, name: &str) -> R<()> {
        self.plain()?;
        match name {
            "hlt" => self.ins(Mn::Wfi, &[]).map(|_| ()),
            "cli" => self.ins(Mn::Msr, &[Operand::PState(crate::a64::PState::DaifSet), imm(3)]).map(|_| ()),
            "sti" => self.ins(Mn::Msr, &[Operand::PState(crate::a64::PState::DaifClr), imm(3)]).map(|_| ()),
            "pause" => self.ins(Mn::Yield, &[]).map(|_| ()),
            other => Err(format!("internal error: cpu.{} on aarch64", other)),
        }
    }

    /// Byte loops eight at a time, with the destination and the source or byte pushed and the count in x0; in sandbox mode both ranges are checked first.
    fn copy_set(&mut self, copy: bool) -> R<()> {
        self.plain()?;
        if self.sandbox.is_some() {
            self.ins(Mn::Mov, &[X2, X0])?;
            if copy {
                self.ins(Mn::Ldr, &[X0, mem(Mem::at(Reg::SP))])?;
                self.check_bounds(None, 0)?;
            }
            self.ins(Mn::Ldr, &[X0, mem(Mem::off(Reg::SP, 16))])?;
            self.check_bounds(None, 0)?;
            self.ins(Mn::Mov, &[X0, X2])?;
        }
        self.ins(Mn::Mov, &[X2, X0])?;
        self.pop_reg(X1)?;
        self.pop_reg(X3)?;
        if !copy {
            self.ins(Mn::And, &[X4, X1, imm(0xFF)])?;
            self.mov_imm(X5, 0x0101_0101_0101_0101)?;
            self.ins(Mn::Mul, &[X4, X4, X5])?;
        }
        self.move_bytes(!copy)
    }

    fn call_service(&mut self, slot: usize, args: usize) -> R<()> {
        self.plain()?;
        self.load_slot(X16, slot)?;
        self.ins(Mn::Blr, &[X16])?;
        self.add_const(SP, SP, 16 * args as i64)
    }
}
