//! Operand model of the AArch64 encoder: registers, operands, conditions, mnemonics and the names of system registers and operations.

/// A general-purpose register; number 31 is sp or wsp when `sp` is set and xzr or wzr otherwise.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reg {
    pub n: u8,
    pub x: bool,
    pub sp: bool,
}

impl Reg {
    pub const SP: Reg = Reg { n: 31, x: true, sp: true };
    pub const WSP: Reg = Reg { n: 31, x: false, sp: true };
    pub const XZR: Reg = Reg { n: 31, x: true, sp: false };
    pub const WZR: Reg = Reg { n: 31, x: false, sp: false };

    pub const fn x(n: u8) -> Reg {
        Reg { n, x: true, sp: false }
    }

    pub const fn w(n: u8) -> Reg {
        Reg { n, x: false, sp: false }
    }

    pub fn is_sp(self) -> bool {
        self.n == 31 && self.sp
    }

    pub fn is_zr(self) -> bool {
        self.n == 31 && !self.sp
    }

    /// The zero register of the same width.
    pub fn zr(self) -> Reg {
        if self.x { Reg::XZR } else { Reg::WZR }
    }

    pub fn name(self) -> String {
        match (self.n, self.x, self.sp) {
            (31, true, true) => "sp".to_string(),
            (31, false, true) => "wsp".to_string(),
            (31, true, false) => "xzr".to_string(),
            (31, false, false) => "wzr".to_string(),
            (n, true, _) => format!("x{}", n),
            (n, false, _) => format!("w{}", n),
        }
    }

    pub fn from_name(s: &str) -> Option<Reg> {
        match s {
            "sp" => return Some(Reg::SP),
            "wsp" => return Some(Reg::WSP),
            "xzr" => return Some(Reg::XZR),
            "wzr" => return Some(Reg::WZR),
            _ => {}
        }
        let (x, digits) = if let Some(d) = s.strip_prefix('x') {
            (true, d)
        } else if let Some(d) = s.strip_prefix('w') {
            (false, d)
        } else {
            return None;
        };
        let n = small_number(digits)?;
        if n > 30 {
            return None;
        }
        Some(Reg { n: n as u8, x, sp: false })
    }
}

/// The size of a floating-point and SIMD register.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FSize {
    S,
    D,
    Q,
}

/// A floating-point and SIMD register: s0 to s31, d0 to d31, q0 to q31.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FReg {
    pub n: u8,
    pub size: FSize,
}

impl FReg {
    pub const fn s(n: u8) -> FReg {
        FReg { n, size: FSize::S }
    }

    pub const fn d(n: u8) -> FReg {
        FReg { n, size: FSize::D }
    }

    pub const fn q(n: u8) -> FReg {
        FReg { n, size: FSize::Q }
    }

    pub fn name(self) -> String {
        let p = match self.size {
            FSize::S => 's',
            FSize::D => 'd',
            FSize::Q => 'q',
        };
        format!("{}{}", p, self.n)
    }

    pub fn from_name(s: &str) -> Option<FReg> {
        let size = match s.as_bytes().first()? {
            b's' => FSize::S,
            b'd' => FSize::D,
            b'q' => FSize::Q,
            _ => return None,
        };
        let n = small_number(&s[1..])?;
        if n > 31 {
            return None;
        }
        Some(FReg { n: n as u8, size })
    }
}

/// Decimal digits without a leading zero, as in register numbers.
fn small_number(d: &str) -> Option<u32> {
    if d.is_empty() || d.len() > 2 || !d.bytes().all(|b| b.is_ascii_digit()) || (d.len() == 2 && d.starts_with('0')) {
        return None;
    }
    d.parse().ok()
}

/// A condition code in hardware order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cond(pub u8);

const COND_NAMES: [&str; 16] = ["eq", "ne", "hs", "lo", "mi", "pl", "vs", "vc", "hi", "ls", "ge", "lt", "gt", "le", "al", "nv"];

impl Cond {
    pub const EQ: Cond = Cond(0);
    pub const NE: Cond = Cond(1);
    pub const HS: Cond = Cond(2);
    pub const LO: Cond = Cond(3);
    pub const MI: Cond = Cond(4);
    pub const PL: Cond = Cond(5);
    pub const VS: Cond = Cond(6);
    pub const VC: Cond = Cond(7);
    pub const HI: Cond = Cond(8);
    pub const LS: Cond = Cond(9);
    pub const GE: Cond = Cond(10);
    pub const LT: Cond = Cond(11);
    pub const GT: Cond = Cond(12);
    pub const LE: Cond = Cond(13);
    pub const AL: Cond = Cond(14);
    pub const NV: Cond = Cond(15);

    pub fn name(self) -> &'static str {
        COND_NAMES[(self.0 & 15) as usize]
    }

    pub fn from_name(s: &str) -> Option<Cond> {
        match s {
            "cs" => Some(Cond::HS),
            "cc" => Some(Cond::LO),
            _ => COND_NAMES.iter().position(|n| *n == s).map(|i| Cond(i as u8)),
        }
    }

    pub fn invert(self) -> Cond {
        Cond(self.0 ^ 1)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShiftKind {
    Lsl = 0,
    Lsr = 1,
    Asr = 2,
    Ror = 3,
}

impl ShiftKind {
    pub fn name(self) -> &'static str {
        match self {
            ShiftKind::Lsl => "lsl",
            ShiftKind::Lsr => "lsr",
            ShiftKind::Asr => "asr",
            ShiftKind::Ror => "ror",
        }
    }

    pub fn from_name(s: &str) -> Option<ShiftKind> {
        match s {
            "lsl" => Some(ShiftKind::Lsl),
            "lsr" => Some(ShiftKind::Lsr),
            "asr" => Some(ShiftKind::Asr),
            "ror" => Some(ShiftKind::Ror),
            _ => None,
        }
    }
}

/// An extend in hardware order, the `option` field of extended registers and register offsets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExtendKind {
    Uxtb = 0,
    Uxth = 1,
    Uxtw = 2,
    Uxtx = 3,
    Sxtb = 4,
    Sxth = 5,
    Sxtw = 6,
    Sxtx = 7,
}

const EXTEND_NAMES: [&str; 8] = ["uxtb", "uxth", "uxtw", "uxtx", "sxtb", "sxth", "sxtw", "sxtx"];
const EXTENDS: [ExtendKind; 8] = [
    ExtendKind::Uxtb,
    ExtendKind::Uxth,
    ExtendKind::Uxtw,
    ExtendKind::Uxtx,
    ExtendKind::Sxtb,
    ExtendKind::Sxth,
    ExtendKind::Sxtw,
    ExtendKind::Sxtx,
];

impl ExtendKind {
    pub fn name(self) -> &'static str {
        EXTEND_NAMES[self as usize]
    }

    pub fn from_name(s: &str) -> Option<ExtendKind> {
        EXTEND_NAMES.iter().position(|n| *n == s).map(|i| EXTENDS[i])
    }
}

/// How a memory operand adds to its base: an offset, an offset with writeback before or after the access, or a register.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Index {
    Off(i64),
    Pre(i64),
    Post(i64),
    Reg(Reg, ExtendKind, Option<u8>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mem {
    pub base: Reg,
    pub index: Index,
}

impl Mem {
    pub fn at(base: Reg) -> Mem {
        Mem { base, index: Index::Off(0) }
    }

    pub fn off(base: Reg, v: i64) -> Mem {
        Mem { base, index: Index::Off(v) }
    }

    pub fn pre(base: Reg, v: i64) -> Mem {
        Mem { base, index: Index::Pre(v) }
    }

    pub fn post(base: Reg, v: i64) -> Mem {
        Mem { base, index: Index::Post(v) }
    }

    /// A register offset; `lsl` with an x register is written as `ExtendKind::Uxtx`.
    pub fn reg(base: Reg, index: Reg, ext: ExtendKind, amount: Option<u8>) -> Mem {
        Mem { base, index: Index::Reg(index, ext, amount) }
    }
}

/// The fields of `msr` with an immediate.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PState {
    SpSel,
    DaifSet,
    DaifClr,
}

impl PState {
    pub fn name(self) -> &'static str {
        match self {
            PState::SpSel => "spsel",
            PState::DaifSet => "daifset",
            PState::DaifClr => "daifclr",
        }
    }

    pub fn from_name(s: &str) -> Option<PState> {
        match s {
            "spsel" => Some(PState::SpSel),
            "daifset" => Some(PState::DaifSet),
            "daifclr" => Some(PState::DaifClr),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Operand {
    Reg(Reg),
    FReg(FReg),
    Imm(i64),
    Shift(ShiftKind, u8),
    Extend(ExtendKind, Option<u8>),
    Mem(Mem),
    /// A byte offset from the instruction, or from its page for `adrp`.
    Rel(i64),
    Cond(Cond),
    /// A system register as op0:op1:CRn:CRm:op2 in 16 bits.
    SysReg(u16),
    PState(PState),
    Barrier(u8),
    /// An operation of `tlbi`, `dc`, `ic` or `at` as op1:CRn:CRm:op2 in 14 bits.
    SysOp(u16),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mn {
    Add,
    Adds,
    Sub,
    Subs,
    Cmp,
    Cmn,
    Neg,
    Negs,
    Mov,
    Movz,
    Movn,
    Movk,
    And,
    Ands,
    Orr,
    Eor,
    Bic,
    Bics,
    Orn,
    Eon,
    Tst,
    Mvn,
    Lsl,
    Lsr,
    Asr,
    Ror,
    Ubfm,
    Sbfm,
    Ubfx,
    Sbfx,
    Ubfiz,
    Sbfiz,
    Uxtb,
    Uxth,
    Sxtb,
    Sxth,
    Sxtw,
    Extr,
    Adr,
    Adrp,
    Madd,
    Msub,
    Mul,
    Smulh,
    Umulh,
    Udiv,
    Sdiv,
    Csel,
    Csinc,
    Csinv,
    Csneg,
    Cset,
    Csetm,
    Cinc,
    Cneg,
    Clz,
    Rbit,
    Rev,
    Rev16,
    Rev32,
    Ldr,
    Str,
    Ldrb,
    Strb,
    Ldrh,
    Strh,
    Ldrsb,
    Ldrsh,
    Ldrsw,
    Ldur,
    Stur,
    Ldurb,
    Sturb,
    Ldurh,
    Sturh,
    Ldursb,
    Ldursh,
    Ldursw,
    Ldp,
    Stp,
    Ldxr,
    Stxr,
    Ldaxr,
    Stlxr,
    Ldxrb,
    Stxrb,
    Ldaxrb,
    Stlxrb,
    Ldxrh,
    Stxrh,
    Ldaxrh,
    Stlxrh,
    Ldar,
    Stlr,
    Ldarb,
    Stlrb,
    Ldarh,
    Stlrh,
    Clrex,
    B,
    Bl,
    Bcond(Cond),
    Cbz,
    Cbnz,
    Tbz,
    Tbnz,
    Br,
    Blr,
    Ret,
    Nop,
    Yield,
    Wfe,
    Wfi,
    Sev,
    Sevl,
    Isb,
    Dsb,
    Dmb,
    Svc,
    Hvc,
    Smc,
    Brk,
    Eret,
    Mrs,
    Msr,
    Tlbi,
    Dc,
    Ic,
    At,
    Fmov,
    Fadd,
    Fsub,
    Fmul,
    Fdiv,
    Fneg,
    Fabs,
    Fsqrt,
    Fcmp,
    Fcvt,
    Scvtf,
    Ucvtf,
    Fcvtzs,
    Fcvtzu,
}

const PLAIN: &[(&str, Mn)] = &[
    ("add", Mn::Add),
    ("adds", Mn::Adds),
    ("sub", Mn::Sub),
    ("subs", Mn::Subs),
    ("cmp", Mn::Cmp),
    ("cmn", Mn::Cmn),
    ("neg", Mn::Neg),
    ("negs", Mn::Negs),
    ("mov", Mn::Mov),
    ("movz", Mn::Movz),
    ("movn", Mn::Movn),
    ("movk", Mn::Movk),
    ("and", Mn::And),
    ("ands", Mn::Ands),
    ("orr", Mn::Orr),
    ("eor", Mn::Eor),
    ("bic", Mn::Bic),
    ("bics", Mn::Bics),
    ("orn", Mn::Orn),
    ("eon", Mn::Eon),
    ("tst", Mn::Tst),
    ("mvn", Mn::Mvn),
    ("lsl", Mn::Lsl),
    ("lsr", Mn::Lsr),
    ("asr", Mn::Asr),
    ("ror", Mn::Ror),
    ("ubfm", Mn::Ubfm),
    ("sbfm", Mn::Sbfm),
    ("ubfx", Mn::Ubfx),
    ("sbfx", Mn::Sbfx),
    ("ubfiz", Mn::Ubfiz),
    ("sbfiz", Mn::Sbfiz),
    ("uxtb", Mn::Uxtb),
    ("uxth", Mn::Uxth),
    ("sxtb", Mn::Sxtb),
    ("sxth", Mn::Sxth),
    ("sxtw", Mn::Sxtw),
    ("extr", Mn::Extr),
    ("adr", Mn::Adr),
    ("adrp", Mn::Adrp),
    ("madd", Mn::Madd),
    ("msub", Mn::Msub),
    ("mul", Mn::Mul),
    ("smulh", Mn::Smulh),
    ("umulh", Mn::Umulh),
    ("udiv", Mn::Udiv),
    ("sdiv", Mn::Sdiv),
    ("csel", Mn::Csel),
    ("csinc", Mn::Csinc),
    ("csinv", Mn::Csinv),
    ("csneg", Mn::Csneg),
    ("cset", Mn::Cset),
    ("csetm", Mn::Csetm),
    ("cinc", Mn::Cinc),
    ("cneg", Mn::Cneg),
    ("clz", Mn::Clz),
    ("rbit", Mn::Rbit),
    ("rev", Mn::Rev),
    ("rev16", Mn::Rev16),
    ("rev32", Mn::Rev32),
    ("ldr", Mn::Ldr),
    ("str", Mn::Str),
    ("ldrb", Mn::Ldrb),
    ("strb", Mn::Strb),
    ("ldrh", Mn::Ldrh),
    ("strh", Mn::Strh),
    ("ldrsb", Mn::Ldrsb),
    ("ldrsh", Mn::Ldrsh),
    ("ldrsw", Mn::Ldrsw),
    ("ldur", Mn::Ldur),
    ("stur", Mn::Stur),
    ("ldurb", Mn::Ldurb),
    ("sturb", Mn::Sturb),
    ("ldurh", Mn::Ldurh),
    ("sturh", Mn::Sturh),
    ("ldursb", Mn::Ldursb),
    ("ldursh", Mn::Ldursh),
    ("ldursw", Mn::Ldursw),
    ("ldp", Mn::Ldp),
    ("stp", Mn::Stp),
    ("ldxr", Mn::Ldxr),
    ("stxr", Mn::Stxr),
    ("ldaxr", Mn::Ldaxr),
    ("stlxr", Mn::Stlxr),
    ("ldxrb", Mn::Ldxrb),
    ("stxrb", Mn::Stxrb),
    ("ldaxrb", Mn::Ldaxrb),
    ("stlxrb", Mn::Stlxrb),
    ("ldxrh", Mn::Ldxrh),
    ("stxrh", Mn::Stxrh),
    ("ldaxrh", Mn::Ldaxrh),
    ("stlxrh", Mn::Stlxrh),
    ("ldar", Mn::Ldar),
    ("stlr", Mn::Stlr),
    ("ldarb", Mn::Ldarb),
    ("stlrb", Mn::Stlrb),
    ("ldarh", Mn::Ldarh),
    ("stlrh", Mn::Stlrh),
    ("clrex", Mn::Clrex),
    ("b", Mn::B),
    ("bl", Mn::Bl),
    ("cbz", Mn::Cbz),
    ("cbnz", Mn::Cbnz),
    ("tbz", Mn::Tbz),
    ("tbnz", Mn::Tbnz),
    ("br", Mn::Br),
    ("blr", Mn::Blr),
    ("ret", Mn::Ret),
    ("nop", Mn::Nop),
    ("yield", Mn::Yield),
    ("wfe", Mn::Wfe),
    ("wfi", Mn::Wfi),
    ("sev", Mn::Sev),
    ("sevl", Mn::Sevl),
    ("isb", Mn::Isb),
    ("dsb", Mn::Dsb),
    ("dmb", Mn::Dmb),
    ("svc", Mn::Svc),
    ("hvc", Mn::Hvc),
    ("smc", Mn::Smc),
    ("brk", Mn::Brk),
    ("eret", Mn::Eret),
    ("mrs", Mn::Mrs),
    ("msr", Mn::Msr),
    ("tlbi", Mn::Tlbi),
    ("dc", Mn::Dc),
    ("ic", Mn::Ic),
    ("at", Mn::At),
    ("fmov", Mn::Fmov),
    ("fadd", Mn::Fadd),
    ("fsub", Mn::Fsub),
    ("fmul", Mn::Fmul),
    ("fdiv", Mn::Fdiv),
    ("fneg", Mn::Fneg),
    ("fabs", Mn::Fabs),
    ("fsqrt", Mn::Fsqrt),
    ("fcmp", Mn::Fcmp),
    ("fcvt", Mn::Fcvt),
    ("scvtf", Mn::Scvtf),
    ("ucvtf", Mn::Ucvtf),
    ("fcvtzs", Mn::Fcvtzs),
    ("fcvtzu", Mn::Fcvtzu),
];

impl Mn {
    pub fn name(self) -> String {
        match self {
            Mn::Bcond(c) => format!("b.{}", c.name()),
            _ => PLAIN.iter().find(|(_, m)| *m == self).map(|(n, _)| n.to_string()).unwrap_or_default(),
        }
    }

    pub fn from_name(s: &str) -> Option<Mn> {
        if let Some(c) = s.strip_prefix("b.") {
            return Cond::from_name(c).map(Mn::Bcond);
        }
        PLAIN.iter().find(|(n, _)| *n == s).map(|(_, m)| *m)
    }
}

/// Packs a system register's fields into the 16 bits of `Operand::SysReg`.
pub const fn sysreg(op0: u16, op1: u16, crn: u16, crm: u16, op2: u16) -> u16 {
    op0 << 14 | op1 << 11 | crn << 7 | crm << 3 | op2
}

/// The system registers known by name.
pub const SYSREGS: &[(&str, u16)] = &[
    ("midr_el1", sysreg(3, 0, 0, 0, 0)),
    ("mpidr_el1", sysreg(3, 0, 0, 0, 5)),
    ("id_aa64pfr0_el1", sysreg(3, 0, 0, 4, 0)),
    ("id_aa64isar0_el1", sysreg(3, 0, 0, 6, 0)),
    ("id_aa64mmfr0_el1", sysreg(3, 0, 0, 7, 0)),
    ("sctlr_el1", sysreg(3, 0, 1, 0, 0)),
    ("actlr_el1", sysreg(3, 0, 1, 0, 1)),
    ("cpacr_el1", sysreg(3, 0, 1, 0, 2)),
    ("ttbr0_el1", sysreg(3, 0, 2, 0, 0)),
    ("ttbr1_el1", sysreg(3, 0, 2, 0, 1)),
    ("tcr_el1", sysreg(3, 0, 2, 0, 2)),
    ("spsr_el1", sysreg(3, 0, 4, 0, 0)),
    ("elr_el1", sysreg(3, 0, 4, 0, 1)),
    ("sp_el0", sysreg(3, 0, 4, 1, 0)),
    ("spsel", sysreg(3, 0, 4, 2, 0)),
    ("currentel", sysreg(3, 0, 4, 2, 2)),
    ("esr_el1", sysreg(3, 0, 5, 2, 0)),
    ("far_el1", sysreg(3, 0, 6, 0, 0)),
    ("par_el1", sysreg(3, 0, 7, 4, 0)),
    ("mair_el1", sysreg(3, 0, 10, 2, 0)),
    ("vbar_el1", sysreg(3, 0, 12, 0, 0)),
    ("isr_el1", sysreg(3, 0, 12, 1, 0)),
    ("contextidr_el1", sysreg(3, 0, 13, 0, 1)),
    ("tpidr_el1", sysreg(3, 0, 13, 0, 4)),
    ("cntkctl_el1", sysreg(3, 0, 14, 1, 0)),
    ("ccsidr_el1", sysreg(3, 1, 0, 0, 0)),
    ("clidr_el1", sysreg(3, 1, 0, 0, 1)),
    ("csselr_el1", sysreg(3, 2, 0, 0, 0)),
    ("ctr_el0", sysreg(3, 3, 0, 0, 1)),
    ("dczid_el0", sysreg(3, 3, 0, 0, 7)),
    ("nzcv", sysreg(3, 3, 4, 2, 0)),
    ("daif", sysreg(3, 3, 4, 2, 1)),
    ("fpcr", sysreg(3, 3, 4, 4, 0)),
    ("fpsr", sysreg(3, 3, 4, 4, 1)),
    ("tpidr_el0", sysreg(3, 3, 13, 0, 2)),
    ("tpidrro_el0", sysreg(3, 3, 13, 0, 3)),
    ("cntfrq_el0", sysreg(3, 3, 14, 0, 0)),
    ("cntpct_el0", sysreg(3, 3, 14, 0, 1)),
    ("cntvct_el0", sysreg(3, 3, 14, 0, 2)),
    ("cntp_tval_el0", sysreg(3, 3, 14, 2, 0)),
    ("cntp_ctl_el0", sysreg(3, 3, 14, 2, 1)),
    ("cntp_cval_el0", sysreg(3, 3, 14, 2, 2)),
    ("cntv_tval_el0", sysreg(3, 3, 14, 3, 0)),
    ("cntv_ctl_el0", sysreg(3, 3, 14, 3, 1)),
    ("cntv_cval_el0", sysreg(3, 3, 14, 3, 2)),
    ("vpidr_el2", sysreg(3, 4, 0, 0, 0)),
    ("vmpidr_el2", sysreg(3, 4, 0, 0, 5)),
    ("sctlr_el2", sysreg(3, 4, 1, 0, 0)),
    ("hcr_el2", sysreg(3, 4, 1, 1, 0)),
    ("cptr_el2", sysreg(3, 4, 1, 1, 2)),
    ("hstr_el2", sysreg(3, 4, 1, 1, 3)),
    ("spsr_el2", sysreg(3, 4, 4, 0, 0)),
    ("elr_el2", sysreg(3, 4, 4, 0, 1)),
    ("sp_el1", sysreg(3, 4, 4, 1, 0)),
    ("esr_el2", sysreg(3, 4, 5, 2, 0)),
    ("vbar_el2", sysreg(3, 4, 12, 0, 0)),
    ("cntvoff_el2", sysreg(3, 4, 14, 0, 3)),
    ("cnthctl_el2", sysreg(3, 4, 14, 1, 0)),
    ("scr_el3", sysreg(3, 6, 1, 1, 0)),
    ("spsr_el3", sysreg(3, 6, 4, 0, 0)),
    ("elr_el3", sysreg(3, 6, 4, 0, 1)),
];

/// The name of a system register, or its generic form `s3_0_c4_c2_2`.
pub fn sysreg_name(code: u16) -> String {
    if let Some((n, _)) = SYSREGS.iter().find(|(_, c)| *c == code) {
        return n.to_string();
    }
    format!("s{}_{}_c{}_c{}_{}", code >> 14, (code >> 11) & 7, (code >> 7) & 15, (code >> 3) & 15, code & 7)
}

pub fn sysreg_lookup(s: &str) -> Option<u16> {
    SYSREGS.iter().find(|(n, _)| *n == s).map(|(_, c)| *c)
}

/// A system register by name or in the generic form `s3_0_c15_c2_0`.
pub fn sysreg_parse(s: &str) -> Option<u16> {
    if let Some(c) = sysreg_lookup(s) {
        return Some(c);
    }
    let parts: Vec<&str> = s.strip_prefix('s')?.split('_').collect();
    if parts.len() != 5 {
        return None;
    }
    let f = [
        small_number(parts[0])?,
        small_number(parts[1])?,
        small_number(parts[2].strip_prefix('c')?)?,
        small_number(parts[3].strip_prefix('c')?)?,
        small_number(parts[4])?,
    ];
    if f[0] > 3 || f[1] > 7 || f[2] > 15 || f[3] > 15 || f[4] > 7 {
        return None;
    }
    Some(sysreg(f[0] as u16, f[1] as u16, f[2] as u16, f[3] as u16, f[4] as u16))
}

/// Packs an operation's fields into the 14 bits of `Operand::SysOp`.
pub const fn sysop(op1: u16, crn: u16, crm: u16, op2: u16) -> u16 {
    op1 << 11 | crn << 7 | crm << 3 | op2
}

/// The operations of `tlbi`, `dc`, `ic` and `at`: name, mnemonic, code, and whether the operation takes a register.
pub const SYSOPS: &[(&str, Mn, u16, bool)] = &[
    ("vmalle1is", Mn::Tlbi, sysop(0, 8, 3, 0), false),
    ("vae1is", Mn::Tlbi, sysop(0, 8, 3, 1), true),
    ("aside1is", Mn::Tlbi, sysop(0, 8, 3, 2), true),
    ("vaae1is", Mn::Tlbi, sysop(0, 8, 3, 3), true),
    ("vale1is", Mn::Tlbi, sysop(0, 8, 3, 5), true),
    ("vaale1is", Mn::Tlbi, sysop(0, 8, 3, 7), true),
    ("vmalle1", Mn::Tlbi, sysop(0, 8, 7, 0), false),
    ("vae1", Mn::Tlbi, sysop(0, 8, 7, 1), true),
    ("aside1", Mn::Tlbi, sysop(0, 8, 7, 2), true),
    ("vaae1", Mn::Tlbi, sysop(0, 8, 7, 3), true),
    ("vale1", Mn::Tlbi, sysop(0, 8, 7, 5), true),
    ("vaale1", Mn::Tlbi, sysop(0, 8, 7, 7), true),
    ("alle2is", Mn::Tlbi, sysop(4, 8, 3, 0), false),
    ("alle1is", Mn::Tlbi, sysop(4, 8, 3, 4), false),
    ("vmalls12e1is", Mn::Tlbi, sysop(4, 8, 3, 6), false),
    ("alle2", Mn::Tlbi, sysop(4, 8, 7, 0), false),
    ("vae2", Mn::Tlbi, sysop(4, 8, 7, 1), true),
    ("alle1", Mn::Tlbi, sysop(4, 8, 7, 4), false),
    ("vmalls12e1", Mn::Tlbi, sysop(4, 8, 7, 6), false),
    ("ivac", Mn::Dc, sysop(0, 7, 6, 1), true),
    ("isw", Mn::Dc, sysop(0, 7, 6, 2), true),
    ("csw", Mn::Dc, sysop(0, 7, 10, 2), true),
    ("cisw", Mn::Dc, sysop(0, 7, 14, 2), true),
    ("zva", Mn::Dc, sysop(3, 7, 4, 1), true),
    ("cvac", Mn::Dc, sysop(3, 7, 10, 1), true),
    ("cvau", Mn::Dc, sysop(3, 7, 11, 1), true),
    ("civac", Mn::Dc, sysop(3, 7, 14, 1), true),
    ("ialluis", Mn::Ic, sysop(0, 7, 1, 0), false),
    ("iallu", Mn::Ic, sysop(0, 7, 5, 0), false),
    ("ivau", Mn::Ic, sysop(3, 7, 5, 1), true),
    ("s1e1r", Mn::At, sysop(0, 7, 8, 0), true),
    ("s1e1w", Mn::At, sysop(0, 7, 8, 1), true),
    ("s1e0r", Mn::At, sysop(0, 7, 8, 2), true),
    ("s1e0w", Mn::At, sysop(0, 7, 8, 3), true),
];

pub fn sysop_entry(code: u16) -> Option<&'static (&'static str, Mn, u16, bool)> {
    SYSOPS.iter().find(|e| e.2 == code)
}

pub fn sysop_lookup(mn: Mn, s: &str) -> Option<u16> {
    SYSOPS.iter().find(|e| e.1 == mn && e.0 == s).map(|e| e.2)
}

const BARRIER_NAMES: [&str; 16] = ["", "oshld", "oshst", "osh", "", "nshld", "nshst", "nsh", "", "ishld", "ishst", "ish", "", "ld", "st", "sy"];

/// The name of a barrier option, or `#n` for one without a name.
pub fn barrier_name(n: u8) -> String {
    match BARRIER_NAMES.get(n as usize) {
        Some(s) if !s.is_empty() => s.to_string(),
        _ => format!("#{}", n),
    }
}

pub fn barrier_lookup(s: &str) -> Option<u8> {
    if s.is_empty() {
        return None;
    }
    BARRIER_NAMES.iter().position(|n| *n == s).map(|i| i as u8)
}
