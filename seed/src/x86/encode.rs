//! Instruction encoder for 16-, 32- and 64-bit code; one addressing path, no optimizations.

use super::text::text;
use super::types::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    pub pos: usize,
    pub size: usize,
}

/// Layout of an emitted instruction; positions are relative to its first byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Encoded {
    pub len: usize,
    pub disp: Option<Field>,
    pub imm: Option<Field>,
    pub rel: Option<Field>,
}

pub fn fits_i8(v: i64) -> bool {
    (-128..=127).contains(&v)
}

pub fn fits_i16(v: i64) -> bool {
    (-32768..=32767).contains(&v)
}

pub fn fits_i32(v: i64) -> bool {
    (i32::MIN as i64..=i32::MAX as i64).contains(&v)
}

pub fn fits_u32(v: i64) -> bool {
    (0..=u32::MAX as i64).contains(&v)
}

type R<T> = Result<T, String>;

struct Enc {
    mode: Mode,
    prefixes: Vec<u8>,
    rex_w: bool,
    rex_r: bool,
    rex_x: bool,
    rex_b: bool,
    rex_needed: bool,
    rex_forbidden: bool,
    opcode: Vec<u8>,
    modrm: Option<u8>,
    sib: Option<u8>,
    disp: Option<(i64, usize)>,
    imm: Option<(i64, usize)>,
    imm2: Option<(i64, usize)>,
    rel: Option<(i64, usize)>,
}

impl Enc {
    fn new(mode: Mode) -> Enc {
        Enc {
            mode,
            prefixes: Vec::new(),
            rex_w: false,
            rex_r: false,
            rex_x: false,
            rex_b: false,
            rex_needed: false,
            rex_forbidden: false,
            opcode: Vec::new(),
            modrm: None,
            sib: None,
            disp: None,
            imm: None,
            imm2: None,
            rel: None,
        }
    }

    fn op(&mut self, bytes: &[u8]) {
        self.opcode.extend_from_slice(bytes);
    }

    fn prefix(&mut self, p: u8) {
        self.prefixes.push(p);
    }

    fn opsize(&mut self, w: Width) -> R<()> {
        match (self.mode, w) {
            (_, Width::B8) => Ok(()),
            (Mode::Real16, Width::B16) | (Mode::Prot32, Width::B32) | (Mode::Long64, Width::B32) => Ok(()),
            (Mode::Real16, Width::B32) | (Mode::Prot32, Width::B16) | (Mode::Long64, Width::B16) => {
                self.prefix(0x66);
                Ok(())
            }
            (Mode::Long64, Width::B64) => {
                self.rex_w = true;
                Ok(())
            }
            (_, Width::B64) => Err("64-bit operands need 64-bit mode".to_string()),
        }
    }

    fn check_reg(&mut self, r: Reg) -> R<()> {
        if self.mode != Mode::Long64 && (r.ext() || r.width == Width::B64 || r.needs_rex()) {
            return Err(format!("register {} needs 64-bit mode", r.name()));
        }
        if r.needs_rex() {
            self.rex_needed = true;
        }
        if r.high {
            self.rex_forbidden = true;
        }
        Ok(())
    }

    fn modrm_reg(&mut self, r: Reg) -> R<u8> {
        self.check_reg(r)?;
        self.rex_r = r.ext();
        Ok(r.low())
    }

    fn rm(&mut self, reg_field: u8, rm: &Operand) -> R<()> {
        match rm {
            Operand::Reg(r) => {
                self.check_reg(*r)?;
                self.rex_b = r.ext();
                self.modrm = Some(0xC0 | (reg_field << 3) | r.low());
                Ok(())
            }
            Operand::Mem(m) => match self.mode {
                Mode::Real16 => self.rm_mem16(reg_field, m),
                _ => self.rm_mem_sib(reg_field, m),
            },
            _ => Err("expected a register or memory operand".to_string()),
        }
    }

    fn rm_mem16(&mut self, reg: u8, m: &Mem) -> R<()> {
        if m.scale > 1 {
            return Err("scaled index addressing is not available in 16-bit mode".to_string());
        }
        let mut regs: Vec<Reg> = Vec::new();
        match m.base {
            Base::Reg(r) => regs.push(r),
            Base::Rip => return Err("rip-relative addressing needs 64-bit mode".to_string()),
            Base::None => {}
        }
        if let Some(i) = m.index {
            regs.push(i);
        }
        for r in &regs {
            if r.width != Width::B16 || r.high {
                return Err(format!("{} cannot address memory in 16-bit mode", r.name()));
            }
        }
        let has = |code: u8| regs.iter().any(|r| r.code == code);
        let (bx, bp, si, di) = (has(3), has(5), has(6), has(7));
        let rm = match regs.len() {
            0 => {
                self.modrm = Some((reg << 3) | 6);
                self.disp = Some((m.disp, 2));
                return Ok(());
            }
            1 => match regs[0].code {
                6 => 4,
                7 => 5,
                5 => 6,
                3 => 7,
                _ => return Err(format!("{} cannot address memory in 16-bit mode", regs[0].name())),
            },
            _ => match (bx, bp, si, di) {
                (true, false, true, false) => 0,
                (true, false, false, true) => 1,
                (false, true, true, false) => 2,
                (false, true, false, true) => 3,
                _ => return Err("invalid 16-bit register pair".to_string()),
            },
        };
        let (md, n) = if m.disp == 0 && !m.disp_full && rm != 6 {
            (0u8, 0usize)
        } else if !m.disp_full && fits_i8(m.disp) {
            (1, 1)
        } else {
            (2, 2)
        };
        self.modrm = Some((md << 6) | (reg << 3) | rm);
        if n > 0 {
            self.disp = Some((m.disp, n));
        }
        Ok(())
    }

    fn rm_mem_sib(&mut self, reg: u8, m: &Mem) -> R<()> {
        let aw = self.mode.addr_width();
        let mut index_bits = 4u8;
        let mut ss = 0u8;
        if let Some(i) = m.index {
            self.check_reg(i)?;
            if i.width != aw || i.high {
                return Err(format!("index register {} does not match the address size", i.name()));
            }
            if i.code == 4 {
                return Err("rsp cannot be an index register".to_string());
            }
            self.rex_x = i.ext();
            index_bits = i.low();
            ss = match m.scale {
                1 => 0,
                2 => 1,
                4 => 2,
                8 => 3,
                s => return Err(format!("invalid scale {}", s)),
            };
        }
        match m.base {
            Base::Rip => {
                if self.mode != Mode::Long64 {
                    return Err("rip-relative addressing needs 64-bit mode".to_string());
                }
                if m.index.is_some() {
                    return Err("rip-relative addressing cannot have an index".to_string());
                }
                self.modrm = Some((reg << 3) | 5);
                self.disp = Some((m.disp, 4));
            }
            Base::None => {
                if m.index.is_some() || self.mode == Mode::Long64 {
                    self.modrm = Some((reg << 3) | 4);
                    self.sib = Some((ss << 6) | (index_bits << 3) | 5);
                } else {
                    self.modrm = Some((reg << 3) | 5);
                }
                self.disp = Some((m.disp, 4));
            }
            Base::Reg(b) => {
                self.check_reg(b)?;
                if b.width != aw || b.high {
                    return Err(format!("base register {} does not match the address size", b.name()));
                }
                self.rex_b = b.ext();
                let (md, n) = if m.disp == 0 && !m.disp_full && b.low() != 5 {
                    (0u8, 0usize)
                } else if !m.disp_full && fits_i8(m.disp) {
                    (1, 1)
                } else {
                    (2, 4)
                };
                if m.index.is_some() || b.low() == 4 {
                    self.modrm = Some((md << 6) | (reg << 3) | 4);
                    self.sib = Some((ss << 6) | (index_bits << 3) | b.low());
                } else {
                    self.modrm = Some((md << 6) | (reg << 3) | b.low());
                }
                if n > 0 {
                    self.disp = Some((m.disp, n));
                }
            }
        }
        Ok(())
    }

    fn rel_size(&self) -> usize {
        if self.mode == Mode::Real16 { 2 } else { 4 }
    }

    fn finish(self, out: &mut Vec<u8>) -> R<Encoded> {
        let start = out.len();
        let rex_any = self.rex_w || self.rex_r || self.rex_x || self.rex_b || self.rex_needed;
        if rex_any && self.mode != Mode::Long64 {
            return Err("this operand combination needs 64-bit mode".to_string());
        }
        if rex_any && self.rex_forbidden {
            return Err("ah, ch, dh and bh cannot be combined with a REX prefix".to_string());
        }
        out.extend_from_slice(&self.prefixes);
        if rex_any {
            let rex = 0x40
                | ((self.rex_w as u8) << 3)
                | ((self.rex_r as u8) << 2)
                | ((self.rex_x as u8) << 1)
                | (self.rex_b as u8);
            out.push(rex);
        }
        out.extend_from_slice(&self.opcode);
        if let Some(m) = self.modrm {
            out.push(m);
        }
        if let Some(s) = self.sib {
            out.push(s);
        }
        let mut disp = None;
        if let Some((v, n)) = self.disp {
            disp = Some(Field { pos: out.len() - start, size: n });
            write_le(out, v, n)?;
        }
        let mut imm = None;
        if let Some((v, n)) = self.imm {
            imm = Some(Field { pos: out.len() - start, size: n });
            write_le(out, v, n)?;
        }
        if let Some((v, n)) = self.imm2 {
            write_le(out, v, n)?;
        }
        let mut rel = None;
        if let Some((target, n)) = self.rel {
            let pos = out.len() - start;
            let len = (pos + n) as i64;
            let v = target - len;
            let ok = if n == 2 { fits_i16(v) } else { fits_i32(v) };
            if !ok {
                return Err(format!("jump target {} out of range", target));
            }
            rel = Some(Field { pos, size: n });
            write_le(out, v, n)?;
        }
        Ok(Encoded { len: out.len() - start, disp, imm, rel })
    }
}

fn write_le(out: &mut Vec<u8>, v: i64, n: usize) -> R<()> {
    let ok = match n {
        1 => (-128..=255).contains(&v),
        2 => (-32768..=65535).contains(&v),
        4 => (i32::MIN as i64..=u32::MAX as i64).contains(&v),
        8 => true,
        _ => false,
    };
    if !ok {
        return Err(format!("value {} does not fit in {} bytes", v, n));
    }
    out.extend_from_slice(&v.to_le_bytes()[..n]);
    Ok(())
}

fn rm_width(op: &Operand) -> R<Width> {
    match op {
        Operand::Reg(r) => Ok(r.width),
        Operand::Mem(m) => m.size.ok_or_else(|| "memory operand needs a size (byte, word, dword, qword)".to_string()),
        _ => Err("expected a register or memory operand".to_string()),
    }
}

/// Width of a register/memory operand paired with a register of known width.
fn paired_width(op: &Operand, w: Width) -> R<Width> {
    match op {
        Operand::Reg(r) => {
            if r.width != w {
                return Err("operand widths differ".to_string());
            }
            Ok(w)
        }
        Operand::Mem(m) => {
            mem_size_ok(m, w)?;
            Ok(w)
        }
        _ => Err("expected a register or memory operand".to_string()),
    }
}

fn mem_size_ok(m: &Mem, w: Width) -> R<()> {
    match m.size {
        Some(s) if s != w => Err(format!("operand size mismatch: {} versus {}", s.name(), w.name())),
        _ => Ok(()),
    }
}

fn imm_bytes(w: Width) -> usize {
    match w {
        Width::B8 => 1,
        Width::B16 => 2,
        _ => 4,
    }
}

fn check_imm(w: Width, v: i64) -> R<()> {
    let ok = match w {
        Width::B8 => (-128..=255).contains(&v),
        Width::B16 => (-32768..=65535).contains(&v),
        Width::B32 => (i32::MIN as i64..=u32::MAX as i64).contains(&v),
        Width::B64 => fits_i32(v),
    };
    if ok { Ok(()) } else { Err(format!("immediate {} does not fit a {} operand", v, w.name())) }
}

fn alu_code(mn: Mn) -> Option<u8> {
    match mn {
        Mn::Add => Some(0),
        Mn::Or => Some(1),
        Mn::Adc => Some(2),
        Mn::Sbb => Some(3),
        Mn::And => Some(4),
        Mn::Sub => Some(5),
        Mn::Xor => Some(6),
        Mn::Cmp => Some(7),
        _ => None,
    }
}

fn unary_code(mn: Mn) -> Option<(u8, u8)> {
    match mn {
        Mn::Inc => Some((0xFE, 0)),
        Mn::Dec => Some((0xFE, 1)),
        Mn::Not => Some((0xF6, 2)),
        Mn::Neg => Some((0xF6, 3)),
        Mn::Mul => Some((0xF6, 4)),
        Mn::Imul => Some((0xF6, 5)),
        Mn::Div => Some((0xF6, 6)),
        Mn::Idiv => Some((0xF6, 7)),
        _ => None,
    }
}

fn shift_code(mn: Mn) -> Option<u8> {
    match mn {
        Mn::Shl => Some(4),
        Mn::Shr => Some(5),
        Mn::Sar => Some(7),
        _ => None,
    }
}

/// The instruction a lock prefix applies to.
fn lock_base(mn: Mn) -> Option<Mn> {
    match mn {
        Mn::LockAdd => Some(Mn::Add),
        Mn::LockOr => Some(Mn::Or),
        Mn::LockAnd => Some(Mn::And),
        Mn::LockSub => Some(Mn::Sub),
        Mn::LockXor => Some(Mn::Xor),
        Mn::LockInc => Some(Mn::Inc),
        Mn::LockDec => Some(Mn::Dec),
        Mn::LockNot => Some(Mn::Not),
        Mn::LockNeg => Some(Mn::Neg),
        Mn::LockCmpxchg => Some(Mn::Cmpxchg),
        Mn::LockXadd => Some(Mn::Xadd),
        _ => None,
    }
}

/// Encodes one instruction and appends it to `out`.
pub fn encode(mode: Mode, mn: Mn, ops: &[Operand], out: &mut Vec<u8>) -> R<Encoded> {
    let mut e = Enc::new(mode);
    encode_into(&mut e, mn, ops).map_err(|err| format!("{}: {}", text(mn, ops), err))?;
    e.finish(out).map_err(|err| format!("{}: {}", text(mn, ops), err))
}

fn encode_into(e: &mut Enc, mn: Mn, ops: &[Operand]) -> R<()> {
    use Operand as O;
    if let Some(base) = lock_base(mn) {
        if !matches!(ops.first(), Some(O::Mem(_))) {
            return Err("lock needs a memory destination".to_string());
        }
        e.prefix(0xF0);
        return encode_into(e, base, ops);
    }
    if let Some(code) = alu_code(mn) {
        return encode_alu(e, code, ops);
    }
    if let (Some((base, ext)), [rm]) = (unary_code(mn), ops) {
        let w = rm_width(rm)?;
        e.opsize(w)?;
        e.op(&[if w == Width::B8 { base } else { base | 1 }]);
        return e.rm(ext, rm);
    }
    if let (Some(ext), [rm, count]) = (shift_code(mn), ops) {
        let w = rm_width(rm)?;
        e.opsize(w)?;
        match count {
            O::Reg(c) if c.is(1, Width::B8) => {
                e.op(&[if w == Width::B8 { 0xD2 } else { 0xD3 }]);
                e.rm(ext, rm)?;
            }
            O::Imm(i) => {
                if !(0..=63).contains(&i.value) {
                    return Err("shift count must be between 0 and 63".to_string());
                }
                e.op(&[if w == Width::B8 { 0xC0 } else { 0xC1 }]);
                e.rm(ext, rm)?;
                e.imm = Some((i.value, 1));
            }
            _ => return Err("shift count must be cl or an immediate".to_string()),
        }
        return Ok(());
    }
    match (mn, ops) {
        (Mn::Mov, [O::Reg(d), O::Reg(s)]) => {
            if d.width != s.width {
                return Err("register widths differ".to_string());
            }
            e.opsize(d.width)?;
            e.op(&[if d.width == Width::B8 { 0x88 } else { 0x89 }]);
            let r = e.modrm_reg(*s)?;
            e.rm(r, &O::Reg(*d))
        }
        (Mn::Mov, [O::Mem(m), O::Reg(s)]) => {
            mem_size_ok(m, s.width)?;
            e.opsize(s.width)?;
            e.op(&[if s.width == Width::B8 { 0x88 } else { 0x89 }]);
            let r = e.modrm_reg(*s)?;
            e.rm(r, &O::Mem(*m))
        }
        (Mn::Mov, [O::Reg(d), O::Mem(m)]) => {
            mem_size_ok(m, d.width)?;
            e.opsize(d.width)?;
            e.op(&[if d.width == Width::B8 { 0x8A } else { 0x8B }]);
            let r = e.modrm_reg(*d)?;
            e.rm(r, &O::Mem(*m))
        }
        (Mn::Mov, [O::Reg(d), O::Imm(i)]) => encode_mov_ri(e, *d, *i),
        (Mn::Mov, [O::Mem(m), O::Imm(i)]) => {
            let w = rm_width(&O::Mem(*m))?;
            check_imm(w, i.value)?;
            e.opsize(w)?;
            e.op(&[if w == Width::B8 { 0xC6 } else { 0xC7 }]);
            e.rm(0, &O::Mem(*m))?;
            e.imm = Some((i.value, imm_bytes(w)));
            Ok(())
        }
        (Mn::Mov, [O::SReg(s), O::Reg(r)]) => {
            if r.width == Width::B8 {
                return Err("segment registers need a 16-bit source".to_string());
            }
            e.op(&[0x8E]);
            e.rm(s.code(), &O::Reg(*r))
        }
        (Mn::Mov, [O::Reg(r), O::SReg(s)]) => {
            if r.width == Width::B8 {
                return Err("segment registers need a 16-bit destination".to_string());
            }
            e.op(&[0x8C]);
            e.rm(s.code(), &O::Reg(*r))
        }
        (Mn::Mov, [O::Cr(n), O::Reg(r)]) => {
            check_cr(e.mode, *n, *r)?;
            e.op(&[0x0F, 0x22]);
            e.rm(*n, &O::Reg(*r))
        }
        (Mn::Mov, [O::Reg(r), O::Cr(n)]) => {
            check_cr(e.mode, *n, *r)?;
            e.op(&[0x0F, 0x20]);
            e.rm(*n, &O::Reg(*r))
        }
        (Mn::Movzx | Mn::Movsx, [O::Reg(d), src]) => {
            let sw = rm_width(src)?;
            if d.width == Width::B8 {
                return Err("destination must be wider than a byte".to_string());
            }
            let opc = match (mn, sw) {
                (Mn::Movzx, Width::B8) => 0xB6,
                (Mn::Movzx, Width::B16) => 0xB7,
                (Mn::Movsx, Width::B8) => 0xBE,
                (Mn::Movsx, Width::B16) => 0xBF,
                _ => return Err("source must be a byte or word".to_string()),
            };
            e.opsize(d.width)?;
            e.op(&[0x0F, opc]);
            let r = e.modrm_reg(*d)?;
            e.rm(r, src)
        }
        (Mn::Movsxd, [O::Reg(d), src]) => {
            if d.width != Width::B64 || rm_width(src)? != Width::B32 {
                return Err("movsxd needs a 64-bit destination and a 32-bit source".to_string());
            }
            e.opsize(Width::B64)?;
            e.op(&[0x63]);
            let r = e.modrm_reg(*d)?;
            e.rm(r, src)
        }
        (Mn::Lea, [O::Reg(d), O::Mem(m)]) => {
            if d.width == Width::B8 {
                return Err("lea needs a 16-, 32- or 64-bit destination".to_string());
            }
            e.opsize(d.width)?;
            e.op(&[0x8D]);
            let r = e.modrm_reg(*d)?;
            e.rm(r, &O::Mem(*m))
        }
        (Mn::Xchg, [O::Reg(d), O::Reg(s)]) => {
            if d.width != s.width {
                return Err("register widths differ".to_string());
            }
            e.opsize(d.width)?;
            e.op(&[if d.width == Width::B8 { 0x86 } else { 0x87 }]);
            let r = e.modrm_reg(*s)?;
            e.rm(r, &O::Reg(*d))
        }
        (Mn::Xchg, [O::Mem(m), O::Reg(s)] | [O::Reg(s), O::Mem(m)]) => {
            mem_size_ok(m, s.width)?;
            e.opsize(s.width)?;
            e.op(&[if s.width == Width::B8 { 0x86 } else { 0x87 }]);
            let r = e.modrm_reg(*s)?;
            e.rm(r, &O::Mem(*m))
        }
        (Mn::Cmpxchg | Mn::Xadd, [rm @ (O::Reg(_) | O::Mem(_)), O::Reg(s)]) => {
            let w = paired_width(rm, s.width)?;
            e.opsize(w)?;
            let base: u8 = if mn == Mn::Cmpxchg { 0xB0 } else { 0xC0 };
            e.op(&[0x0F, if w == Width::B8 { base } else { base | 1 }]);
            let r = e.modrm_reg(*s)?;
            e.rm(r, rm)
        }
        (Mn::Push | Mn::Pop, [O::Reg(r)]) => {
            stack_width(e, r.width)?;
            e.check_reg(*r)?;
            e.rex_b = r.ext();
            let base: u8 = if mn == Mn::Push { 0x50 } else { 0x58 };
            e.op(&[base | r.low()]);
            Ok(())
        }
        (Mn::Push, [O::Imm(i)]) => {
            if !i.full && fits_i8(i.value) {
                e.op(&[0x6A]);
                e.imm = Some((i.value, 1));
            } else {
                let n = if e.mode == Mode::Real16 { 2 } else { 4 };
                if n == 4 && !fits_i32(i.value) {
                    return Err("push immediate must fit 32 bits".to_string());
                }
                e.op(&[0x68]);
                e.imm = Some((i.value, n));
            }
            Ok(())
        }
        (Mn::Push, [O::Mem(m)]) => {
            let w = rm_width(&O::Mem(*m))?;
            stack_width(e, w)?;
            e.op(&[0xFF]);
            e.rm(6, &O::Mem(*m))
        }
        (Mn::Pop, [O::Mem(m)]) => {
            let w = rm_width(&O::Mem(*m))?;
            stack_width(e, w)?;
            e.op(&[0x8F]);
            e.rm(0, &O::Mem(*m))
        }
        (Mn::Test, [rm, O::Reg(s)]) => {
            let w = paired_width(rm, s.width)?;
            e.opsize(w)?;
            e.op(&[if w == Width::B8 { 0x84 } else { 0x85 }]);
            let r = e.modrm_reg(*s)?;
            e.rm(r, rm)
        }
        (Mn::Test, [rm, O::Imm(i)]) => {
            let w = rm_width(rm)?;
            check_imm(w, i.value)?;
            e.opsize(w)?;
            e.op(&[if w == Width::B8 { 0xF6 } else { 0xF7 }]);
            e.rm(0, rm)?;
            e.imm = Some((i.value, imm_bytes(w)));
            Ok(())
        }
        (Mn::Imul, [O::Reg(d), src]) => {
            if d.width == Width::B8 {
                return Err("imul needs 16-, 32- or 64-bit operands".to_string());
            }
            paired_width(src, d.width)?;
            e.opsize(d.width)?;
            e.op(&[0x0F, 0xAF]);
            let r = e.modrm_reg(*d)?;
            e.rm(r, src)
        }
        (Mn::Imul, [O::Reg(d), src, O::Imm(i)]) => {
            if d.width == Width::B8 {
                return Err("imul needs 16-, 32- or 64-bit operands".to_string());
            }
            paired_width(src, d.width)?;
            check_imm(d.width, i.value)?;
            e.opsize(d.width)?;
            let r = e.modrm_reg(*d)?;
            if !i.full && fits_i8(i.value) {
                e.op(&[0x6B]);
                e.rm(r, src)?;
                e.imm = Some((i.value, 1));
            } else {
                e.op(&[0x69]);
                e.rm(r, src)?;
                e.imm = Some((i.value, imm_bytes(d.width)));
            }
            Ok(())
        }
        (Mn::Jmp, [O::Rel(t)]) => {
            e.op(&[0xE9]);
            e.rel = Some((*t, e.rel_size()));
            Ok(())
        }
        (Mn::Jcc(cc), [O::Rel(t)]) => {
            e.op(&[0x0F, 0x80 | cc.code()]);
            e.rel = Some((*t, e.rel_size()));
            Ok(())
        }
        (Mn::Call, [O::Rel(t)]) => {
            e.op(&[0xE8]);
            e.rel = Some((*t, e.rel_size()));
            Ok(())
        }
        (Mn::Jmp | Mn::Call, [rm @ (O::Reg(_) | O::Mem(_))]) => {
            paired_width(rm, e.mode.addr_width())?;
            e.op(&[0xFF]);
            e.rm(if mn == Mn::Jmp { 4 } else { 2 }, rm)
        }
        (Mn::Ret, []) => simple(e, &[0xC3]),
        (Mn::Ret, [O::Imm(i)]) => {
            e.op(&[0xC2]);
            e.imm = Some((i.value, 2));
            Ok(())
        }
        (Mn::Setcc(cc), [rm]) => {
            if rm_width(rm)? != Width::B8 {
                return Err("setcc needs a byte operand".to_string());
            }
            e.op(&[0x0F, 0x90 | cc.code()]);
            e.rm(0, rm)
        }
        (Mn::In, [O::Reg(a), O::Reg(dx)]) => {
            check_port_regs(e, *a, *dx)?;
            e.op(&[if a.width == Width::B8 { 0xEC } else { 0xED }]);
            Ok(())
        }
        (Mn::In, [O::Reg(a), O::Imm(p)]) => {
            check_acc(e, *a)?;
            check_port_imm(p.value)?;
            e.op(&[if a.width == Width::B8 { 0xE4 } else { 0xE5 }]);
            e.imm = Some((p.value, 1));
            Ok(())
        }
        (Mn::Out, [O::Reg(dx), O::Reg(a)]) => {
            check_port_regs(e, *a, *dx)?;
            e.op(&[if a.width == Width::B8 { 0xEE } else { 0xEF }]);
            Ok(())
        }
        (Mn::Out, [O::Imm(p), O::Reg(a)]) => {
            check_acc(e, *a)?;
            check_port_imm(p.value)?;
            e.op(&[if a.width == Width::B8 { 0xE6 } else { 0xE7 }]);
            e.imm = Some((p.value, 1));
            Ok(())
        }
        (Mn::Vmxoff | Mn::Vmlaunch | Mn::Vmresume | Mn::Vmcall, []) => {
            vmx_mode(e)?;
            let last = match mn {
                Mn::Vmcall => 0xC1,
                Mn::Vmlaunch => 0xC2,
                Mn::Vmresume => 0xC3,
                _ => 0xC4,
            };
            simple(e, &[0x0F, 0x01, last])
        }
        (Mn::Vmxon | Mn::Vmptrld | Mn::Vmclear, [O::Mem(m)]) => {
            vmx_mode(e)?;
            if m.size.is_some() && m.size != Some(Width::B64) {
                return Err("needs a qword memory operand".to_string());
            }
            match mn {
                Mn::Vmxon => e.prefix(0xF3),
                Mn::Vmclear => e.prefix(0x66),
                _ => {}
            }
            e.op(&[0x0F, 0xC7]);
            e.rm(6, &O::Mem(Mem { size: None, ..*m }))
        }
        (Mn::Vmread, [rm @ (O::Reg(_) | O::Mem(_)), O::Reg(field)]) | (Mn::Vmwrite, [O::Reg(field), rm @ (O::Reg(_) | O::Mem(_))]) => {
            vmx_mode(e)?;
            if field.width != Width::B64 || rm_width(rm).map(|w| w != Width::B64).unwrap_or(false) {
                return Err("needs 64-bit operands".to_string());
            }
            e.op(&[0x0F, if mn == Mn::Vmread { 0x78 } else { 0x79 }]);
            let r = e.modrm_reg(*field)?;
            let rm = match rm {
                O::Mem(m) => O::Mem(Mem { size: None, ..*m }),
                other => *other,
            };
            e.rm(r, &rm)
        }
        (Mn::Invept, [O::Reg(kind), O::Mem(m)]) => {
            vmx_mode(e)?;
            if kind.width != Width::B64 {
                return Err("needs a 64-bit register".to_string());
            }
            e.prefix(0x66);
            e.op(&[0x0F, 0x38, 0x80]);
            let r = e.modrm_reg(*kind)?;
            e.rm(r, &O::Mem(Mem { size: None, ..*m }))
        }
        (Mn::Fxsave | Mn::Fxrstor, [O::Mem(m)]) => {
            if m.size.is_some() {
                return Err("takes a memory operand without a size".to_string());
            }
            e.op(&[0x0F, 0xAE]);
            e.rm(if mn == Mn::Fxsave { 0 } else { 1 }, &O::Mem(*m))
        }
        (Mn::Ldmxcsr | Mn::Stmxcsr, [O::Mem(m)]) => {
            mem_size_ok(m, Width::B32)?;
            e.op(&[0x0F, 0xAE]);
            e.rm(if mn == Mn::Ldmxcsr { 2 } else { 3 }, &O::Mem(Mem { size: None, ..*m }))
        }
        (Mn::Movq | Mn::Movd, [O::Xmm(x), O::Reg(r)]) | (Mn::Movq | Mn::Movd, [O::Reg(r), O::Xmm(x)]) => {
            let want = if mn == Mn::Movq { Width::B64 } else { Width::B32 };
            if r.width != want {
                return Err(format!("needs a {}-bit register", want.bits()));
            }
            let to_xmm = matches!(ops[0], O::Xmm(_));
            e.prefix(0x66);
            if mn == Mn::Movq {
                e.opsize(Width::B64)?;
            }
            e.op(&[0x0F, if to_xmm { 0x6E } else { 0x7E }]);
            let f = xmm_field(e, *x)?;
            e.rm(f, &O::Reg(*r))
        }
        (Mn::Addsd | Mn::Subsd | Mn::Mulsd | Mn::Divsd | Mn::Sqrtsd | Mn::Cvtsd2ss, [O::Xmm(x), src]) => {
            sse_rr(e, 0xF2, scalar_code(mn), *x, src, Width::B64)
        }
        (Mn::Addss | Mn::Subss | Mn::Mulss | Mn::Divss | Mn::Sqrtss | Mn::Cvtss2sd, [O::Xmm(x), src]) => {
            sse_rr(e, 0xF3, scalar_code(mn), *x, src, Width::B32)
        }
        (Mn::Ucomisd, [O::Xmm(x), src]) => sse_rr(e, 0x66, 0x2E, *x, src, Width::B64),
        (Mn::Ucomiss, [O::Xmm(x), src]) => sse_rr(e, 0, 0x2E, *x, src, Width::B32),
        (Mn::Cvtsi2sd | Mn::Cvtsi2ss, [O::Xmm(x), src]) => {
            let w = rm_width(src)?;
            if w != Width::B32 && w != Width::B64 {
                return Err("needs a 32- or 64-bit source".to_string());
            }
            e.prefix(if mn == Mn::Cvtsi2sd { 0xF2 } else { 0xF3 });
            if w == Width::B64 {
                e.opsize(Width::B64)?;
            }
            e.op(&[0x0F, 0x2A]);
            let f = xmm_field(e, *x)?;
            let src = match src {
                O::Mem(m) => O::Mem(Mem { size: None, ..*m }),
                other => *other,
            };
            e.rm(f, &src)
        }
        (Mn::Cvttsd2si | Mn::Cvttss2si, [O::Reg(d), src]) => {
            if d.width != Width::B32 && d.width != Width::B64 {
                return Err("needs a 32- or 64-bit destination".to_string());
            }
            e.prefix(if mn == Mn::Cvttsd2si { 0xF2 } else { 0xF3 });
            if d.width == Width::B64 {
                e.opsize(Width::B64)?;
            }
            e.op(&[0x0F, 0x2C]);
            let f = e.modrm_reg(*d)?;
            xmm_rm(e, f, src, if mn == Mn::Cvttsd2si { Width::B64 } else { Width::B32 })
        }
        (Mn::Hlt, []) => simple(e, &[0xF4]),
        (Mn::Cli, []) => simple(e, &[0xFA]),
        (Mn::Sti, []) => simple(e, &[0xFB]),
        (Mn::Cld, []) => simple(e, &[0xFC]),
        (Mn::Std, []) => simple(e, &[0xFD]),
        (Mn::Pause, []) => simple(e, &[0xF3, 0x90]),
        (Mn::Nop, []) => simple(e, &[0x90]),
        (Mn::Cpuid, []) => simple(e, &[0x0F, 0xA2]),
        (Mn::Rdtsc, []) => simple(e, &[0x0F, 0x31]),
        (Mn::Rdmsr, []) => simple(e, &[0x0F, 0x32]),
        (Mn::Wrmsr, []) => simple(e, &[0x0F, 0x30]),
        (Mn::Mfence, []) => simple(e, &[0x0F, 0xAE, 0xF0]),
        (Mn::Int3, []) => simple(e, &[0xCC]),
        (Mn::Movsb, []) => simple(e, &[0xA4]),
        (Mn::Stosb, []) => simple(e, &[0xAA]),
        (Mn::Lodsb, []) => simple(e, &[0xAC]),
        (Mn::RepMovsb, []) => simple(e, &[0xF3, 0xA4]),
        (Mn::RepStosb, []) => simple(e, &[0xF3, 0xAA]),
        (Mn::RepMovsq | Mn::RepStosq, []) => {
            e.prefix(0xF3);
            e.opsize(Width::B64)?;
            e.op(&[if mn == Mn::RepMovsq { 0xA5 } else { 0xAB }]);
            Ok(())
        }
        (Mn::Cwd, []) => {
            e.opsize(Width::B16)?;
            simple(e, &[0x99])
        }
        (Mn::Cdq, []) => {
            e.opsize(Width::B32)?;
            simple(e, &[0x99])
        }
        (Mn::Cqo, []) => {
            e.opsize(Width::B64)?;
            simple(e, &[0x99])
        }
        (Mn::Iret, []) => {
            if e.mode == Mode::Long64 {
                e.opsize(Width::B64)?;
            }
            simple(e, &[0xCF])
        }
        (Mn::Retf, []) => {
            if e.mode == Mode::Long64 {
                e.opsize(Width::B64)?;
            }
            simple(e, &[0xCB])
        }
        (Mn::Int, [O::Imm(i)]) => {
            if !(0..=255).contains(&i.value) {
                return Err("interrupt number must be between 0 and 255".to_string());
            }
            e.op(&[0xCD]);
            e.imm = Some((i.value, 1));
            Ok(())
        }
        (Mn::Lgdt | Mn::Lidt | Mn::Invlpg, [O::Mem(m)]) => {
            if e.mode == Mode::Real16 && m.size == Some(Width::B32) {
                e.prefix(0x66);
            }
            let ext = match mn {
                Mn::Lgdt => 2,
                Mn::Lidt => 3,
                _ => 7,
            };
            e.op(&[0x0F, 0x01]);
            e.rm(ext, &O::Mem(Mem { size: None, ..*m }))
        }
        (Mn::JmpFar, [O::Far { seg, off, wide }]) => match e.mode {
            Mode::Real16 => {
                if *wide {
                    e.prefix(0x66);
                    e.imm = Some((*off, 4));
                } else {
                    if !(0..=0xFFFF).contains(off) {
                        return Err("far offset does not fit 16 bits".to_string());
                    }
                    e.imm = Some((*off, 2));
                }
                e.op(&[0xEA]);
                e.imm2 = Some((*seg as i64, 2));
                Ok(())
            }
            Mode::Prot32 => {
                e.op(&[0xEA]);
                e.imm = Some((*off, 4));
                e.imm2 = Some((*seg as i64, 2));
                Ok(())
            }
            Mode::Long64 => Err("direct far jumps are not available in 64-bit mode".to_string()),
        },
        (Mn::Bswap, [O::Reg(r)]) => {
            if r.width == Width::B8 || r.width == Width::B16 {
                return Err("bswap needs a 32- or 64-bit register".to_string());
            }
            e.opsize(r.width)?;
            e.check_reg(*r)?;
            e.rex_b = r.ext();
            e.op(&[0x0F, 0xC8 | r.low()]);
            Ok(())
        }
        _ => Err("unsupported operand combination".to_string()),
    }
}

/// The VMX instructions are assembled for 64-bit code only.
fn vmx_mode(e: &Enc) -> R<()> {
    if e.mode != Mode::Long64 {
        return Err("VMX instructions need 64-bit mode".to_string());
    }
    Ok(())
}

/// The ModRM reg field of an SSE register; xmm8 to xmm15 set REX.R.
fn xmm_field(e: &mut Enc, x: u8) -> R<u8> {
    if x > 15 {
        return Err(format!("no register xmm{}", x));
    }
    if x >= 8 {
        if e.mode != Mode::Long64 {
            return Err(format!("register xmm{} needs 64-bit mode", x));
        }
        e.rex_r = true;
    }
    Ok(x & 7)
}

/// The ModRM rm part for an SSE register or a memory operand of width `w`.
fn xmm_rm(e: &mut Enc, reg_field: u8, src: &Operand, w: Width) -> R<()> {
    match src {
        Operand::Xmm(x) => {
            if *x > 15 {
                return Err(format!("no register xmm{}", x));
            }
            if *x >= 8 {
                if e.mode != Mode::Long64 {
                    return Err(format!("register xmm{} needs 64-bit mode", x));
                }
                e.rex_b = true;
            }
            e.modrm = Some(0xC0 | (reg_field << 3) | (x & 7));
            Ok(())
        }
        Operand::Mem(m) => {
            mem_size_ok(m, w)?;
            e.rm(reg_field, &Operand::Mem(Mem { size: None, ..*m }))
        }
        _ => Err("expected an xmm register or memory operand".to_string()),
    }
}

/// A scalar SSE instruction `prefix 0F code /r` with an xmm destination.
fn sse_rr(e: &mut Enc, prefix: u8, code: u8, x: u8, src: &Operand, w: Width) -> R<()> {
    if prefix != 0 {
        e.prefix(prefix);
    }
    e.op(&[0x0F, code]);
    let f = xmm_field(e, x)?;
    xmm_rm(e, f, src, w)
}

fn scalar_code(mn: Mn) -> u8 {
    match mn {
        Mn::Addsd | Mn::Addss => 0x58,
        Mn::Mulsd | Mn::Mulss => 0x59,
        Mn::Subsd | Mn::Subss => 0x5C,
        Mn::Divsd | Mn::Divss => 0x5E,
        Mn::Sqrtsd | Mn::Sqrtss => 0x51,
        _ => 0x5A,
    }
}

fn simple(e: &mut Enc, bytes: &[u8]) -> R<()> {
    e.op(bytes);
    Ok(())
}

fn encode_alu(e: &mut Enc, code: u8, ops: &[Operand]) -> R<()> {
    use Operand as O;
    match ops {
        [dst @ (O::Reg(_) | O::Mem(_)), O::Reg(s)] => {
            let w = paired_width(dst, s.width)?;
            e.opsize(w)?;
            e.op(&[(code << 3) | if w == Width::B8 { 0 } else { 1 }]);
            let r = e.modrm_reg(*s)?;
            e.rm(r, dst)
        }
        [O::Reg(d), O::Mem(m)] => {
            mem_size_ok(m, d.width)?;
            e.opsize(d.width)?;
            e.op(&[(code << 3) | if d.width == Width::B8 { 2 } else { 3 }]);
            let r = e.modrm_reg(*d)?;
            e.rm(r, &O::Mem(*m))
        }
        [dst @ (O::Reg(_) | O::Mem(_)), O::Imm(i)] => {
            let w = rm_width(dst)?;
            check_imm(w, i.value)?;
            e.opsize(w)?;
            if w == Width::B8 {
                e.op(&[0x80]);
                e.rm(code, dst)?;
                e.imm = Some((i.value, 1));
            } else if !i.full && fits_i8(i.value) {
                e.op(&[0x83]);
                e.rm(code, dst)?;
                e.imm = Some((i.value, 1));
            } else {
                e.op(&[0x81]);
                e.rm(code, dst)?;
                e.imm = Some((i.value, imm_bytes(w)));
            }
            Ok(())
        }
        _ => Err("unsupported operand combination".to_string()),
    }
}

fn encode_mov_ri(e: &mut Enc, d: Reg, i: Imm) -> R<()> {
    e.check_reg(d)?;
    e.rex_b = d.ext();
    match d.width {
        Width::B8 => {
            check_imm(Width::B8, i.value)?;
            e.op(&[0xB0 | d.low()]);
            e.imm = Some((i.value, 1));
        }
        Width::B16 => {
            check_imm(Width::B16, i.value)?;
            e.opsize(Width::B16)?;
            e.op(&[0xB8 | d.low()]);
            e.imm = Some((i.value, 2));
        }
        Width::B32 => {
            check_imm(Width::B32, i.value)?;
            e.opsize(Width::B32)?;
            e.op(&[0xB8 | d.low()]);
            e.imm = Some((i.value, 4));
        }
        Width::B64 => {
            if e.mode != Mode::Long64 {
                return Err("64-bit operands need 64-bit mode".to_string());
            }
            if !i.full && fits_i32(i.value) {
                e.rex_w = true;
                e.op(&[0xC7]);
                e.modrm = Some(0xC0 | d.low());
                e.imm = Some((i.value, 4));
            } else if !i.full && fits_u32(i.value) {
                e.op(&[0xB8 | d.low()]);
                e.imm = Some((i.value, 4));
            } else {
                e.rex_w = true;
                e.op(&[0xB8 | d.low()]);
                e.imm = Some((i.value, 8));
            }
        }
    }
    Ok(())
}

fn stack_width(e: &mut Enc, w: Width) -> R<()> {
    match (e.mode, w) {
        (Mode::Long64, Width::B64) | (Mode::Prot32, Width::B32) | (Mode::Real16, Width::B16) => Ok(()),
        (Mode::Long64, Width::B16) | (Mode::Prot32, Width::B16) | (Mode::Real16, Width::B32) => {
            e.prefix(0x66);
            Ok(())
        }
        _ => Err("operand size is not valid for push or pop in this mode".to_string()),
    }
}

fn check_cr(mode: Mode, n: u8, r: Reg) -> R<()> {
    if n > 4 {
        return Err("only cr0 to cr4 are supported".to_string());
    }
    let want = if mode == Mode::Long64 { Width::B64 } else { Width::B32 };
    if r.width != want || r.high {
        return Err(format!("control register moves need a {} register", want.name()));
    }
    Ok(())
}

fn check_acc(e: &mut Enc, a: Reg) -> R<()> {
    if a.code != 0 || a.high {
        return Err("port I/O uses al, ax or eax".to_string());
    }
    match a.width {
        Width::B8 => Ok(()),
        Width::B16 | Width::B32 => e.opsize(a.width),
        Width::B64 => Err("port I/O uses al, ax or eax".to_string()),
    }
}

fn check_port_regs(e: &mut Enc, a: Reg, dx: Reg) -> R<()> {
    if !dx.is(2, Width::B16) {
        return Err("the port register must be dx".to_string());
    }
    check_acc(e, a)
}

fn check_port_imm(p: i64) -> R<()> {
    if (0..=255).contains(&p) { Ok(()) } else { Err("port number must be between 0 and 255".to_string()) }
}
