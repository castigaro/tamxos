//! Operand model: modes, widths, registers, memory operands, mnemonics.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Real16,
    Prot32,
    Long64,
}

impl Mode {
    pub fn addr_width(self) -> Width {
        match self {
            Mode::Real16 => Width::B16,
            Mode::Prot32 => Width::B32,
            Mode::Long64 => Width::B64,
        }
    }

    pub fn bits(self) -> u32 {
        match self {
            Mode::Real16 => 16,
            Mode::Prot32 => 32,
            Mode::Long64 => 64,
        }
    }

    pub fn from_bits(bits: u32) -> Option<Mode> {
        match bits {
            16 => Some(Mode::Real16),
            32 => Some(Mode::Prot32),
            64 => Some(Mode::Long64),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Width {
    B8,
    B16,
    B32,
    B64,
}

impl Width {
    pub fn bytes(self) -> usize {
        match self {
            Width::B8 => 1,
            Width::B16 => 2,
            Width::B32 => 4,
            Width::B64 => 8,
        }
    }

    pub fn bits(self) -> u32 {
        self.bytes() as u32 * 8
    }

    pub fn name(self) -> &'static str {
        match self {
            Width::B8 => "byte",
            Width::B16 => "word",
            Width::B32 => "dword",
            Width::B64 => "qword",
        }
    }

    pub fn from_name(s: &str) -> Option<Width> {
        match s {
            "byte" => Some(Width::B8),
            "word" => Some(Width::B16),
            "dword" => Some(Width::B32),
            "qword" => Some(Width::B64),
            _ => None,
        }
    }
}

/// A general-purpose register; `high` marks ah, ch, dh, bh.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reg {
    pub code: u8,
    pub width: Width,
    pub high: bool,
}

const NAMES64: [&str; 8] = ["rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi"];
const NAMES32: [&str; 8] = ["eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi"];
const NAMES16: [&str; 8] = ["ax", "cx", "dx", "bx", "sp", "bp", "si", "di"];
const NAMES8: [&str; 8] = ["al", "cl", "dl", "bl", "spl", "bpl", "sil", "dil"];
const NAMES8H: [&str; 4] = ["ah", "ch", "dh", "bh"];

impl Reg {
    pub const fn new(code: u8, width: Width) -> Reg {
        Reg { code, width, high: false }
    }

    pub const fn high8(code: u8) -> Reg {
        Reg { code, width: Width::B8, high: true }
    }

    pub fn low(self) -> u8 {
        self.code & 7
    }

    pub fn ext(self) -> bool {
        self.code >= 8
    }

    /// spl, bpl, sil and dil are only reachable with a REX prefix.
    pub fn needs_rex(self) -> bool {
        self.width == Width::B8 && !self.high && (4..8).contains(&self.code)
    }

    pub fn is(self, code: u8, width: Width) -> bool {
        self.code == code && self.width == width && !self.high
    }

    pub fn name(self) -> String {
        if self.high {
            return NAMES8H[(self.code - 4) as usize].to_string();
        }
        if self.code >= 8 {
            let suffix = match self.width {
                Width::B8 => "b",
                Width::B16 => "w",
                Width::B32 => "d",
                Width::B64 => "",
            };
            return format!("r{}{}", self.code, suffix);
        }
        let table = match self.width {
            Width::B8 => &NAMES8,
            Width::B16 => &NAMES16,
            Width::B32 => &NAMES32,
            Width::B64 => &NAMES64,
        };
        table[self.code as usize].to_string()
    }

    pub fn from_name(s: &str) -> Option<Reg> {
        for (i, n) in NAMES8H.iter().enumerate() {
            if *n == s {
                return Some(Reg::high8(4 + i as u8));
            }
        }
        for (width, table) in [
            (Width::B8, &NAMES8),
            (Width::B16, &NAMES16),
            (Width::B32, &NAMES32),
            (Width::B64, &NAMES64),
        ] {
            for (i, n) in table.iter().enumerate() {
                if *n == s {
                    return Some(Reg::new(i as u8, width));
                }
            }
        }
        let rest = s.strip_prefix('r')?;
        let (digits, width) = if let Some(d) = rest.strip_suffix('b') {
            (d, Width::B8)
        } else if let Some(d) = rest.strip_suffix('w') {
            (d, Width::B16)
        } else if let Some(d) = rest.strip_suffix('d') {
            (d, Width::B32)
        } else {
            (rest, Width::B64)
        };
        let code: u8 = digits.parse().ok()?;
        if (8..16).contains(&code) { Some(Reg::new(code, width)) } else { None }
    }
}

pub mod regs {
    use super::{Reg, Width};
    pub const AL: Reg = Reg::new(0, Width::B8);
    pub const CL: Reg = Reg::new(1, Width::B8);
    pub const DL: Reg = Reg::new(2, Width::B8);
    pub const BL: Reg = Reg::new(3, Width::B8);
    pub const AH: Reg = Reg::high8(4);
    pub const CH: Reg = Reg::high8(5);
    pub const DH: Reg = Reg::high8(6);
    pub const BH: Reg = Reg::high8(7);
    pub const SPL: Reg = Reg::new(4, Width::B8);
    pub const SIL: Reg = Reg::new(6, Width::B8);
    pub const R8B: Reg = Reg::new(8, Width::B8);
    pub const AX: Reg = Reg::new(0, Width::B16);
    pub const CX: Reg = Reg::new(1, Width::B16);
    pub const DX: Reg = Reg::new(2, Width::B16);
    pub const BX: Reg = Reg::new(3, Width::B16);
    pub const SP: Reg = Reg::new(4, Width::B16);
    pub const BP: Reg = Reg::new(5, Width::B16);
    pub const SI: Reg = Reg::new(6, Width::B16);
    pub const DI: Reg = Reg::new(7, Width::B16);
    pub const EAX: Reg = Reg::new(0, Width::B32);
    pub const ECX: Reg = Reg::new(1, Width::B32);
    pub const EDX: Reg = Reg::new(2, Width::B32);
    pub const EBX: Reg = Reg::new(3, Width::B32);
    pub const ESP: Reg = Reg::new(4, Width::B32);
    pub const EBP: Reg = Reg::new(5, Width::B32);
    pub const ESI: Reg = Reg::new(6, Width::B32);
    pub const EDI: Reg = Reg::new(7, Width::B32);
    pub const R8D: Reg = Reg::new(8, Width::B32);
    pub const RAX: Reg = Reg::new(0, Width::B64);
    pub const RCX: Reg = Reg::new(1, Width::B64);
    pub const RDX: Reg = Reg::new(2, Width::B64);
    pub const RBX: Reg = Reg::new(3, Width::B64);
    pub const RSP: Reg = Reg::new(4, Width::B64);
    pub const RBP: Reg = Reg::new(5, Width::B64);
    pub const RSI: Reg = Reg::new(6, Width::B64);
    pub const RDI: Reg = Reg::new(7, Width::B64);
    pub const R8: Reg = Reg::new(8, Width::B64);
    pub const R9: Reg = Reg::new(9, Width::B64);
    pub const R10: Reg = Reg::new(10, Width::B64);
    pub const R11: Reg = Reg::new(11, Width::B64);
    pub const R12: Reg = Reg::new(12, Width::B64);
    pub const R13: Reg = Reg::new(13, Width::B64);
    pub const R14: Reg = Reg::new(14, Width::B64);
    pub const R15: Reg = Reg::new(15, Width::B64);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SReg {
    Es = 0,
    Cs = 1,
    Ss = 2,
    Ds = 3,
    Fs = 4,
    Gs = 5,
}

impl SReg {
    pub fn code(self) -> u8 {
        self as u8
    }

    pub fn name(self) -> &'static str {
        match self {
            SReg::Es => "es",
            SReg::Cs => "cs",
            SReg::Ss => "ss",
            SReg::Ds => "ds",
            SReg::Fs => "fs",
            SReg::Gs => "gs",
        }
    }

    pub fn from_name(s: &str) -> Option<SReg> {
        match s {
            "es" => Some(SReg::Es),
            "cs" => Some(SReg::Cs),
            "ss" => Some(SReg::Ss),
            "ds" => Some(SReg::Ds),
            "fs" => Some(SReg::Fs),
            "gs" => Some(SReg::Gs),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Base {
    None,
    Reg(Reg),
    Rip,
}

/// A memory operand; `disp_full` forces the full-size displacement for label operands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mem {
    pub base: Base,
    pub index: Option<Reg>,
    pub scale: u8,
    pub disp: i64,
    pub disp_full: bool,
    pub size: Option<Width>,
}

impl Mem {
    pub fn at(base: Reg) -> Mem {
        Mem { base: Base::Reg(base), index: None, scale: 1, disp: 0, disp_full: false, size: None }
    }

    pub fn at_disp(base: Reg, disp: i64) -> Mem {
        Mem { disp, ..Mem::at(base) }
    }

    pub fn rip(disp: i64) -> Mem {
        Mem { base: Base::Rip, index: None, scale: 1, disp, disp_full: true, size: None }
    }

    pub fn abs(disp: i64) -> Mem {
        Mem { base: Base::None, index: None, scale: 1, disp, disp_full: true, size: None }
    }

    pub fn index(self, index: Reg, scale: u8) -> Mem {
        Mem { index: Some(index), scale, ..self }
    }

    pub fn sized(self, size: Width) -> Mem {
        Mem { size: Some(size), ..self }
    }

    pub fn full(self) -> Mem {
        Mem { disp_full: true, ..self }
    }
}

/// An immediate; `full` forces the full-size encoding for label operands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Imm {
    pub value: i64,
    pub full: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Operand {
    Reg(Reg),
    Mem(Mem),
    Imm(Imm),
    /// Jump or call target relative to the start of the instruction.
    Rel(i64),
    Far { seg: u16, off: i64, wide: bool },
    SReg(SReg),
    Cr(u8),
    /// An SSE register, xmm0 to xmm15.
    Xmm(u8),
}

impl Operand {
    pub fn imm(value: i64) -> Operand {
        Operand::Imm(Imm { value, full: false })
    }

    pub fn imm_full(value: i64) -> Operand {
        Operand::Imm(Imm { value, full: true })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cc {
    O = 0,
    No = 1,
    B = 2,
    Ae = 3,
    E = 4,
    Ne = 5,
    Be = 6,
    A = 7,
    S = 8,
    Ns = 9,
    P = 10,
    Np = 11,
    L = 12,
    Ge = 13,
    Le = 14,
    G = 15,
}

impl Cc {
    pub fn code(self) -> u8 {
        self as u8
    }

    pub fn name(self) -> &'static str {
        match self {
            Cc::O => "o",
            Cc::No => "no",
            Cc::B => "b",
            Cc::Ae => "ae",
            Cc::E => "e",
            Cc::Ne => "ne",
            Cc::Be => "be",
            Cc::A => "a",
            Cc::S => "s",
            Cc::Ns => "ns",
            Cc::P => "p",
            Cc::Np => "np",
            Cc::L => "l",
            Cc::Ge => "ge",
            Cc::Le => "le",
            Cc::G => "g",
        }
    }

    pub fn from_name(s: &str) -> Option<Cc> {
        match s {
            "o" => Some(Cc::O),
            "no" => Some(Cc::No),
            "b" | "c" | "nae" => Some(Cc::B),
            "ae" | "nb" | "nc" => Some(Cc::Ae),
            "e" | "z" => Some(Cc::E),
            "ne" | "nz" => Some(Cc::Ne),
            "be" | "na" => Some(Cc::Be),
            "a" | "nbe" => Some(Cc::A),
            "s" => Some(Cc::S),
            "ns" => Some(Cc::Ns),
            "p" | "pe" => Some(Cc::P),
            "np" | "po" => Some(Cc::Np),
            "l" | "nge" => Some(Cc::L),
            "ge" | "nl" => Some(Cc::Ge),
            "le" | "ng" => Some(Cc::Le),
            "g" | "nle" => Some(Cc::G),
            _ => None,
        }
    }

    pub fn invert(self) -> Cc {
        match self {
            Cc::O => Cc::No,
            Cc::No => Cc::O,
            Cc::B => Cc::Ae,
            Cc::Ae => Cc::B,
            Cc::E => Cc::Ne,
            Cc::Ne => Cc::E,
            Cc::Be => Cc::A,
            Cc::A => Cc::Be,
            Cc::S => Cc::Ns,
            Cc::Ns => Cc::S,
            Cc::P => Cc::Np,
            Cc::Np => Cc::P,
            Cc::L => Cc::Ge,
            Cc::Ge => Cc::L,
            Cc::Le => Cc::G,
            Cc::G => Cc::Le,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mn {
    Mov,
    Movzx,
    Movsx,
    Movsxd,
    Lea,
    Xchg,
    Push,
    Pop,
    Add,
    Or,
    Adc,
    Sbb,
    And,
    Sub,
    Xor,
    Cmp,
    Test,
    Inc,
    Dec,
    Neg,
    Not,
    Mul,
    Imul,
    Div,
    Idiv,
    Shl,
    Shr,
    Sar,
    Jmp,
    Jcc(Cc),
    Call,
    Ret,
    Setcc(Cc),
    In,
    Out,
    Hlt,
    Cli,
    Sti,
    Cld,
    Std,
    Pause,
    Nop,
    Lgdt,
    Lidt,
    Invlpg,
    Rdmsr,
    Wrmsr,
    Cpuid,
    Rdtsc,
    Iret,
    Int,
    Int3,
    RepMovsb,
    RepStosb,
    RepMovsq,
    RepStosq,
    Movsb,
    Stosb,
    Lodsb,
    Cwd,
    Cdq,
    Cqo,
    JmpFar,
    Bswap,
    Retf,
    Cmpxchg,
    Xadd,
    Mfence,
    LockAdd,
    LockOr,
    LockAnd,
    LockSub,
    LockXor,
    LockInc,
    LockDec,
    LockNot,
    LockNeg,
    LockCmpxchg,
    LockXadd,
    Vmxon,
    Vmxoff,
    Vmlaunch,
    Vmresume,
    Vmcall,
    Vmread,
    Vmwrite,
    Vmptrld,
    Vmclear,
    Invept,
    Fxsave,
    Fxrstor,
    Movq,
    Movd,
    Addsd,
    Subsd,
    Mulsd,
    Divsd,
    Sqrtsd,
    Addss,
    Subss,
    Mulss,
    Divss,
    Sqrtss,
    Ucomisd,
    Ucomiss,
    Cvtsi2sd,
    Cvtsi2ss,
    Cvttsd2si,
    Cvttss2si,
    Cvtss2sd,
    Cvtsd2ss,
    Ldmxcsr,
    Stmxcsr,
}

const PLAIN: [(&str, Mn); 111] = [
    ("mov", Mn::Mov),
    ("movzx", Mn::Movzx),
    ("movsx", Mn::Movsx),
    ("movsxd", Mn::Movsxd),
    ("lea", Mn::Lea),
    ("xchg", Mn::Xchg),
    ("push", Mn::Push),
    ("pop", Mn::Pop),
    ("add", Mn::Add),
    ("or", Mn::Or),
    ("adc", Mn::Adc),
    ("sbb", Mn::Sbb),
    ("and", Mn::And),
    ("sub", Mn::Sub),
    ("xor", Mn::Xor),
    ("cmp", Mn::Cmp),
    ("test", Mn::Test),
    ("inc", Mn::Inc),
    ("dec", Mn::Dec),
    ("neg", Mn::Neg),
    ("not", Mn::Not),
    ("mul", Mn::Mul),
    ("imul", Mn::Imul),
    ("div", Mn::Div),
    ("idiv", Mn::Idiv),
    ("shl", Mn::Shl),
    ("shr", Mn::Shr),
    ("sar", Mn::Sar),
    ("jmp", Mn::Jmp),
    ("call", Mn::Call),
    ("ret", Mn::Ret),
    ("in", Mn::In),
    ("out", Mn::Out),
    ("hlt", Mn::Hlt),
    ("cli", Mn::Cli),
    ("sti", Mn::Sti),
    ("cld", Mn::Cld),
    ("std", Mn::Std),
    ("pause", Mn::Pause),
    ("nop", Mn::Nop),
    ("lgdt", Mn::Lgdt),
    ("lidt", Mn::Lidt),
    ("invlpg", Mn::Invlpg),
    ("rdmsr", Mn::Rdmsr),
    ("wrmsr", Mn::Wrmsr),
    ("cpuid", Mn::Cpuid),
    ("rdtsc", Mn::Rdtsc),
    ("iret", Mn::Iret),
    ("int", Mn::Int),
    ("int3", Mn::Int3),
    ("rep movsb", Mn::RepMovsb),
    ("rep stosb", Mn::RepStosb),
    ("rep movsq", Mn::RepMovsq),
    ("rep stosq", Mn::RepStosq),
    ("movsb", Mn::Movsb),
    ("stosb", Mn::Stosb),
    ("lodsb", Mn::Lodsb),
    ("cwd", Mn::Cwd),
    ("cdq", Mn::Cdq),
    ("cqo", Mn::Cqo),
    ("jmpf", Mn::JmpFar),
    ("bswap", Mn::Bswap),
    ("retf", Mn::Retf),
    ("cmpxchg", Mn::Cmpxchg),
    ("xadd", Mn::Xadd),
    ("mfence", Mn::Mfence),
    ("lock add", Mn::LockAdd),
    ("lock or", Mn::LockOr),
    ("lock and", Mn::LockAnd),
    ("lock sub", Mn::LockSub),
    ("lock xor", Mn::LockXor),
    ("lock inc", Mn::LockInc),
    ("lock dec", Mn::LockDec),
    ("lock not", Mn::LockNot),
    ("lock neg", Mn::LockNeg),
    ("lock cmpxchg", Mn::LockCmpxchg),
    ("lock xadd", Mn::LockXadd),
    ("vmxon", Mn::Vmxon),
    ("vmxoff", Mn::Vmxoff),
    ("vmlaunch", Mn::Vmlaunch),
    ("vmresume", Mn::Vmresume),
    ("vmcall", Mn::Vmcall),
    ("vmread", Mn::Vmread),
    ("vmwrite", Mn::Vmwrite),
    ("vmptrld", Mn::Vmptrld),
    ("vmclear", Mn::Vmclear),
    ("invept", Mn::Invept),
    ("fxsave", Mn::Fxsave),
    ("fxrstor", Mn::Fxrstor),
    ("movq", Mn::Movq),
    ("movd", Mn::Movd),
    ("addsd", Mn::Addsd),
    ("subsd", Mn::Subsd),
    ("mulsd", Mn::Mulsd),
    ("divsd", Mn::Divsd),
    ("sqrtsd", Mn::Sqrtsd),
    ("addss", Mn::Addss),
    ("subss", Mn::Subss),
    ("mulss", Mn::Mulss),
    ("divss", Mn::Divss),
    ("sqrtss", Mn::Sqrtss),
    ("ucomisd", Mn::Ucomisd),
    ("ucomiss", Mn::Ucomiss),
    ("cvtsi2sd", Mn::Cvtsi2sd),
    ("cvtsi2ss", Mn::Cvtsi2ss),
    ("cvttsd2si", Mn::Cvttsd2si),
    ("cvttss2si", Mn::Cvttss2si),
    ("cvtss2sd", Mn::Cvtss2sd),
    ("cvtsd2ss", Mn::Cvtsd2ss),
    ("ldmxcsr", Mn::Ldmxcsr),
    ("stmxcsr", Mn::Stmxcsr),
];

impl Mn {
    pub fn name(self) -> String {
        match self {
            Mn::Jcc(cc) => format!("j{}", cc.name()),
            Mn::Setcc(cc) => format!("set{}", cc.name()),
            _ => PLAIN.iter().find(|(_, m)| *m == self).map(|(n, _)| n.to_string()).unwrap_or_default(),
        }
    }

    pub fn from_name(s: &str) -> Option<Mn> {
        if let Some((_, m)) = PLAIN.iter().find(|(n, _)| *n == s) {
            return Some(*m);
        }
        match s {
            "iretq" | "iretd" => return Some(Mn::Iret),
            "retfq" => return Some(Mn::Retf),
            "sal" => return Some(Mn::Shl),
            _ => {}
        }
        if let Some(cc) = s.strip_prefix('j').and_then(Cc::from_name) {
            return Some(Mn::Jcc(cc));
        }
        if let Some(cc) = s.strip_prefix("set").and_then(Cc::from_name) {
            return Some(Mn::Setcc(cc));
        }
        None
    }
}
