//! The project's own assembler for boot code and `asm proc` bodies, for x86 and AArch64: two passes, fixed-size branches.

pub mod lexer;
mod parser;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_a64;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::a64;
use crate::x86::{Base, Mem, Mn, Mode, Operand, encode};
use parser::{DataItem, Expr, Item, Line, OperandAst};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FixupKind {
    /// PC-relative: value = symbol + addend - (blob base + end).
    Rel { end: usize },
    /// Absolute: value = symbol + addend.
    Abs,
    /// AArch64: the PC-relative field of the word at pos takes symbol + addend - (blob base + pos), between pages for adrp.
    A64(a64::RelKind),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fixup {
    pub pos: usize,
    pub size: usize,
    pub kind: FixupKind,
    pub symbol: String,
    pub addend: i64,
}

#[derive(Clone, Debug)]
pub struct Assembled {
    pub bytes: Vec<u8>,
    pub symbols: Vec<(String, i64)>,
    pub fixups: Vec<Fixup>,
    pub listing: String,
}

#[derive(Clone, Copy, Debug)]
struct Sym {
    value: i64,
    is_label: bool,
}

#[derive(Clone, Debug)]
struct Val {
    value: i64,
    sym: Option<String>,
    has_label: bool,
    unknown: bool,
}

#[derive(Clone, Copy, Debug)]
enum FieldSel {
    Imm,
    Disp,
    Rel,
}

struct Pending {
    field: FieldSel,
    rel: bool,
    symbol: String,
    addend: i64,
}

type R<T> = Result<T, String>;

struct Asm<'a> {
    src_lines: Vec<&'a str>,
    is_extern: &'a dyn Fn(&str) -> bool,
    symbols: HashMap<String, Sym>,
    mode: Mode,
    org: i64,
    offset: usize,
    pass: u8,
    out: Vec<u8>,
    fixups: Vec<Fixup>,
    listing: String,
    last_global: String,
    forward_refs: RefCell<HashSet<String>>,
    a64: bool,
}

/// Assembles x86 `src`; `is_extern` names symbols the caller resolves later through fixups.
pub fn assemble(src: &str, file: &str, mode: Mode, org: i64, is_extern: &dyn Fn(&str) -> bool) -> R<Assembled> {
    assemble_arch(src, file, mode, false, org, is_extern)
}

/// Assembles AArch64 `src` in the dialect of docs/language/asm-a64.md.
pub fn assemble_a64(src: &str, file: &str, org: i64, is_extern: &dyn Fn(&str) -> bool) -> R<Assembled> {
    assemble_arch(src, file, Mode::Long64, true, org, is_extern)
}

fn assemble_arch(src: &str, file: &str, mode: Mode, a64: bool, org: i64, is_extern: &dyn Fn(&str) -> bool) -> R<Assembled> {
    let toks = lexer::lex(src).map_err(|e| format!("{}: {}", file, e))?;
    let lines = parser::parse(&toks, a64).map_err(|e| format!("{}: {}", file, e))?;
    let mut a = Asm {
        src_lines: src.lines().collect(),
        is_extern,
        symbols: HashMap::new(),
        mode,
        org,
        offset: 0,
        pass: 1,
        out: Vec::new(),
        fixups: Vec::new(),
        listing: String::new(),
        last_global: String::new(),
        forward_refs: RefCell::new(HashSet::new()),
        a64,
    };
    let mut pass1_len = 0usize;
    for pass in 1..=2 {
        a.pass = pass;
        a.mode = mode;
        a.org = org;
        a.offset = 0;
        a.last_global.clear();
        a.out.clear();
        a.fixups.clear();
        a.listing.clear();
        for line in &lines {
            a.do_line(line).map_err(|e| format!("{}:{}: {}", file, line.no, e))?;
        }
        if pass == 1 {
            pass1_len = a.offset;
        } else if a.offset != pass1_len {
            return Err(format!("{}: internal error: size changed between passes", file));
        }
    }
    let mut symbols: Vec<(String, i64)> = a.symbols.iter().map(|(k, v)| (k.clone(), v.value)).collect();
    symbols.sort();
    Ok(Assembled { bytes: a.out, symbols, fixups: a.fixups, listing: a.listing })
}

impl<'a> Asm<'a> {
    fn do_line(&mut self, line: &Line) -> R<()> {
        let addr = self.org + self.offset as i64;
        let out_start = self.out.len();
        for item in &line.items {
            self.do_item(item)?;
        }
        if self.pass == 2 {
            let bytes = &self.out[out_start..];
            let mut hex = String::new();
            for (i, b) in bytes.iter().take(8).enumerate() {
                if i > 0 {
                    hex.push(' ');
                }
                hex.push_str(&format!("{:02X}", b));
            }
            if bytes.len() > 8 {
                hex.push_str(" ..");
            }
            let text = self.src_lines.get(line.no - 1).copied().unwrap_or("");
            self.listing.push_str(&format!("{:08X}  {:<26} {}\n", addr, hex, text.trim_end()));
        }
        Ok(())
    }

    fn do_item(&mut self, item: &Item) -> R<()> {
        match item {
            Item::Label(name) => {
                let full = self.full_name(name);
                if !name.starts_with('.') {
                    self.last_global = name.clone();
                }
                let value = self.org + self.offset as i64;
                if self.pass == 1 {
                    if self.symbols.contains_key(&full) {
                        return Err(format!("duplicate label '{}'", full));
                    }
                    self.symbols.insert(full, Sym { value, is_label: true });
                } else if self.symbols[&full].value != value {
                    return Err(format!("internal error: label '{}' moved between passes", full));
                }
                Ok(())
            }
            Item::Equ(name, e) => {
                let v = self.eval(e)?;
                if v.sym.is_some() || v.unknown {
                    return Err(format!("'{}' must be defined before use with a known value", name));
                }
                if self.pass == 1 {
                    if self.symbols.contains_key(name) {
                        return Err(format!("duplicate symbol '{}'", name));
                    }
                    if self.forward_refs.borrow().contains(name) {
                        return Err(format!("'{}' must be defined before use", name));
                    }
                    self.symbols.insert(name.clone(), Sym { value: v.value, is_label: v.has_label });
                }
                Ok(())
            }
            Item::Org(e) => {
                self.org = self.known(e)?;
                Ok(())
            }
            Item::Bits(e) => {
                if self.a64 {
                    return Err("bits is an x86 directive".to_string());
                }
                let bits = self.known(e)?;
                self.mode = Mode::from_bits(bits as u32).ok_or_else(|| "bits must be 16, 32 or 64".to_string())?;
                Ok(())
            }
            Item::Align(e) => {
                let n = self.known(e)?;
                if n <= 0 {
                    return Err("alignment must be positive".to_string());
                }
                let addr = self.org + self.offset as i64;
                let pad = (n - addr.rem_euclid(n)) % n;
                self.emit(&vec![0u8; pad as usize]);
                Ok(())
            }
            Item::Data { size, items } => {
                for d in items {
                    match d {
                        DataItem::Str(s) => {
                            if *size != 1 {
                                return Err("strings are only allowed with db".to_string());
                            }
                            self.emit(s);
                        }
                        DataItem::Expr(e) => {
                            let v = self.eval(e)?;
                            if let Some(sym) = v.sym {
                                if self.pass == 2 {
                                    self.fixups.push(Fixup {
                                        pos: self.offset,
                                        size: *size,
                                        kind: FixupKind::Abs,
                                        symbol: sym,
                                        addend: v.value,
                                    });
                                }
                                self.emit_value(0, *size)?;
                            } else {
                                self.emit_value(v.value, *size)?;
                            }
                        }
                    }
                }
                Ok(())
            }
            Item::Times { count, item } => {
                let n = self.known(count)?;
                if n < 0 {
                    return Err("times count must not be negative".to_string());
                }
                for _ in 0..n {
                    self.do_item(item)?;
                }
                Ok(())
            }
            Item::Instr { name, ops } if self.a64 => self.do_instr_a64(name, ops),
            Item::Instr { name, ops } => self.do_instr(name, ops),
        }
    }

    fn do_instr(&mut self, name: &str, ops: &[OperandAst]) -> R<()> {
        let mut mn = Mn::from_name(name).ok_or_else(|| format!("unknown instruction '{}'", name))?;
        if mn == Mn::Jmp && matches!(ops, [OperandAst::Far { .. }]) {
            mn = Mn::JmpFar;
        }
        let start_abs = self.org + self.offset as i64;
        let (ops0, _) = self.convert(mn, ops, start_abs, None)?;
        let mut tmp = Vec::new();
        let enc0 = encode(self.mode, mn, &ops0, &mut tmp)?;
        if self.pass == 1 {
            self.offset += enc0.len;
            return Ok(());
        }
        let (ops1, pending) = self.convert(mn, ops, start_abs, Some(enc0.len))?;
        tmp.clear();
        let enc = encode(self.mode, mn, &ops1, &mut tmp)?;
        if enc.len != enc0.len {
            return Err("internal error: instruction length changed between passes".to_string());
        }
        for p in pending {
            let field = match p.field {
                FieldSel::Imm => enc.imm,
                FieldSel::Disp => enc.disp,
                FieldSel::Rel => enc.rel,
            }
            .ok_or_else(|| "internal error: fixup field missing".to_string())?;
            let kind = if p.rel { FixupKind::Rel { end: self.offset + enc.len } } else { FixupKind::Abs };
            self.fixups.push(Fixup { pos: self.offset + field.pos, size: field.size, kind, symbol: p.symbol, addend: p.addend });
        }
        self.emit(&tmp);
        Ok(())
    }

    fn convert(&self, mn: Mn, ops: &[OperandAst], start_abs: i64, len: Option<usize>) -> R<(Vec<Operand>, Vec<Pending>)> {
        let is_branch = matches!(mn, Mn::Jmp | Mn::Call | Mn::Jcc(_));
        let mut out = Vec::new();
        let mut pending = Vec::new();
        for op in ops {
            match op {
                OperandAst::Reg(r) => out.push(Operand::Reg(*r)),
                OperandAst::SReg(s) => out.push(Operand::SReg(*s)),
                OperandAst::Cr(n) => out.push(Operand::Cr(*n)),
                OperandAst::Xmm(n) => out.push(Operand::Xmm(*n)),
                OperandAst::Imm(e) => {
                    let v = self.eval(e)?;
                    if is_branch {
                        if let Some(sym) = v.sym {
                            out.push(Operand::Rel(len.map(|l| l as i64).unwrap_or(0)));
                            pending.push(Pending { field: FieldSel::Rel, rel: true, symbol: sym, addend: v.value });
                        } else if v.unknown {
                            out.push(Operand::Rel(0));
                        } else {
                            out.push(Operand::Rel(v.value - start_abs));
                        }
                    } else if let Some(sym) = v.sym {
                        out.push(Operand::imm_full(0));
                        pending.push(Pending { field: FieldSel::Imm, rel: false, symbol: sym, addend: v.value });
                    } else if v.has_label {
                        out.push(Operand::imm_full(v.value));
                    } else {
                        out.push(Operand::imm(v.value));
                    }
                }
                OperandAst::Mem { size, base, index, rip, disp } => {
                    let dv = match disp {
                        Some(e) => Some(self.eval(e)?),
                        None => None,
                    };
                    let mut m = Mem {
                        base: if *rip {
                            Base::Rip
                        } else {
                            base.map(Base::Reg).unwrap_or(Base::None)
                        },
                        index: index.map(|(r, _)| r),
                        scale: index.map(|(_, s)| s).unwrap_or(1),
                        disp: 0,
                        disp_full: false,
                        size: *size,
                    };
                    if *rip {
                        m.disp_full = true;
                        if let Some(v) = dv {
                            if let Some(sym) = v.sym {
                                pending.push(Pending { field: FieldSel::Disp, rel: true, symbol: sym, addend: v.value });
                            } else if let (false, Some(l)) = (v.unknown, len) {
                                m.disp = v.value - (start_abs + l as i64);
                            }
                        }
                    } else if let Some(v) = dv {
                        if let Some(sym) = v.sym {
                            m.disp_full = true;
                            pending.push(Pending { field: FieldSel::Disp, rel: false, symbol: sym, addend: v.value });
                        } else {
                            m.disp = v.value;
                            m.disp_full = v.has_label;
                        }
                    }
                    if m.base == Base::None && m.index.is_none() {
                        m.disp_full = true;
                    }
                    out.push(Operand::Mem(m));
                }
                OperandAst::Far { seg, off, wide } => {
                    let s = self.known(seg)?;
                    let o = self.eval(off)?;
                    if o.sym.is_some() {
                        return Err("far jumps cannot target external symbols".to_string());
                    }
                    out.push(Operand::Far { seg: s as u16, off: o.value, wide: *wide });
                }
                _ => return Err("not an x86 operand".to_string()),
            }
        }
        Ok((out, pending))
    }

    /// Pass 1 checks the name and the operands' symbols and counts four bytes; pass 2 encodes.
    fn do_instr_a64(&mut self, name: &str, ops: &[OperandAst]) -> R<()> {
        let mn = a64::Mn::from_name(name).ok_or_else(|| format!("unknown instruction '{}'", name))?;
        let pc = self.org + self.offset as i64;
        let (ops1, pending) = self.convert_a64(mn, ops, pc)?;
        if self.pass == 1 {
            self.offset += 4;
            return Ok(());
        }
        let mut tmp = Vec::new();
        let enc = a64::encode(mn, &ops1, &mut tmp)?;
        if let Some((symbol, addend)) = pending {
            let kind = enc.rel.ok_or_else(|| "internal error: fixup field missing".to_string())?;
            self.fixups.push(Fixup { pos: self.offset, size: 4, kind: FixupKind::A64(kind), symbol, addend });
        }
        self.emit(&tmp);
        Ok(())
    }

    /// A number for an AArch64 operand; unknown in pass 1 counts as 0.
    fn num(&self, e: &Expr) -> R<i64> {
        let v = self.eval(e)?;
        if v.sym.is_some() {
            return Err("external symbols are only allowed as targets and in data".to_string());
        }
        Ok(v.value)
    }

    fn amount(&self, e: &Option<Expr>) -> R<Option<u8>> {
        match e {
            None => Ok(None),
            Some(e) => {
                let v = self.num(e)?;
                if !(0..=255).contains(&v) {
                    return Err("shift amount out of range".to_string());
                }
                Ok(Some(v as u8))
            }
        }
    }

    /// Turns AArch64 operands into encoder operands; names take their meaning from the mnemonic and the position.
    fn convert_a64(&self, mn: a64::Mn, ops: &[OperandAst], pc: i64) -> R<(Vec<a64::Operand>, Option<(String, i64)>)> {
        use a64::Mn as M;
        use a64::Operand as O;
        let target_at = match mn {
            M::B | M::Bl | M::Bcond(_) => Some(0),
            M::Cbz | M::Cbnz | M::Adr | M::Adrp | M::Ldr | M::Ldrsw => Some(1),
            M::Tbz | M::Tbnz => Some(2),
            _ => None,
        };
        let cond_at = match mn {
            M::Csel | M::Csinc | M::Csinv | M::Csneg => Some(3),
            M::Cset | M::Csetm => Some(1),
            M::Cinc | M::Cneg => Some(2),
            _ => None,
        };
        let sysreg_at = match mn {
            M::Mrs => Some(1),
            M::Msr => Some(0),
            _ => None,
        };
        let barrier = matches!(mn, M::Dsb | M::Dmb | M::Isb);
        let sysop = matches!(mn, M::Tlbi | M::Dc | M::Ic | M::At);
        let mut out = Vec::new();
        let mut pending = None;
        for (i, op) in ops.iter().enumerate() {
            let o = match op {
                OperandAst::A64Reg(r) => O::Reg(*r),
                OperandAst::A64FReg(f) => O::FReg(*f),
                OperandAst::Hash(e) | OperandAst::Imm(e) if target_at == Some(i) => {
                    let v = self.eval(e)?;
                    if let Some(sym) = v.sym {
                        pending = Some((sym, v.value));
                        O::Rel(0)
                    } else if v.unknown {
                        O::Rel(0)
                    } else if mn == M::Adrp {
                        O::Rel((v.value & !0xFFF) - (pc & !0xFFF))
                    } else {
                        O::Rel(v.value - pc)
                    }
                }
                OperandAst::Hash(e) if barrier && i == 0 => {
                    let v = self.num(e)?;
                    if !(0..16).contains(&v) {
                        return Err("barrier option out of range".to_string());
                    }
                    O::Barrier(v as u8)
                }
                OperandAst::Hash(e) => O::Imm(self.num(e)?),
                OperandAst::Imm(Expr::Sym(name)) if cond_at == Some(i) => {
                    O::Cond(a64::Cond::from_name(name).ok_or_else(|| format!("unknown condition '{}'", name))?)
                }
                OperandAst::Imm(Expr::Sym(name)) if sysreg_at == Some(i) => match a64::PState::from_name(name) {
                    Some(p) if mn == M::Msr => O::PState(p),
                    _ => O::SysReg(a64::sysreg_parse(name).ok_or_else(|| format!("unknown system register '{}'", name))?),
                },
                OperandAst::Imm(Expr::Sym(name)) if barrier && i == 0 => {
                    O::Barrier(a64::barrier_lookup(name).ok_or_else(|| format!("unknown barrier option '{}'", name))?)
                }
                OperandAst::Imm(Expr::Sym(name)) if sysop && i == 0 => {
                    O::SysOp(a64::sysop_lookup(mn, name).ok_or_else(|| format!("unknown operation '{}'", name))?)
                }
                OperandAst::Imm(Expr::Sym(name)) => return Err(format!("unknown operand '{}'", name)),
                OperandAst::Imm(_) => return Err("immediates are written with '#'".to_string()),
                OperandAst::Mod(name, amount) => {
                    let a = self.amount(amount)?;
                    match a64::ShiftKind::from_name(name) {
                        Some(k) => O::Shift(k, a.ok_or_else(|| format!("{} needs an amount", name))?),
                        None => O::Extend(a64::ExtendKind::from_name(name).unwrap_or(a64::ExtendKind::Uxtx), a),
                    }
                }
                OperandAst::A64Mem { base, off, index, pre, post } => {
                    let idx = if let Some(e) = post {
                        a64::Index::Post(self.num(e)?)
                    } else if let Some((r, ext)) = index {
                        let (k, a) = match ext {
                            None => (a64::ExtendKind::Uxtx, None),
                            Some((name, a)) if name == "lsl" => (a64::ExtendKind::Uxtx, self.amount(a)?),
                            Some((name, a)) => {
                                (a64::ExtendKind::from_name(name).ok_or_else(|| format!("expected an extend, found '{}'", name))?, self.amount(a)?)
                            }
                        };
                        a64::Index::Reg(*r, k, a)
                    } else if let Some(e) = off {
                        let v = self.num(e)?;
                        if *pre { a64::Index::Pre(v) } else { a64::Index::Off(v) }
                    } else {
                        a64::Index::Off(0)
                    };
                    O::Mem(a64::Mem { base: *base, index: idx })
                }
                _ => return Err("not an AArch64 operand".to_string()),
            };
            out.push(o);
        }
        Ok((out, pending))
    }

    fn full_name(&self, name: &str) -> String {
        if name.starts_with('.') { format!("{}{}", self.last_global, name) } else { name.to_string() }
    }

    fn known(&self, e: &Expr) -> R<i64> {
        let v = self.eval(e)?;
        if v.sym.is_some() || v.unknown {
            return Err("this value must be known here; forward references are not allowed".to_string());
        }
        Ok(v.value)
    }

    fn eval(&self, e: &Expr) -> R<Val> {
        let plain = |value: i64| Val { value, sym: None, has_label: false, unknown: false };
        match e {
            Expr::Num(n) => Ok(plain(*n)),
            Expr::Here => Ok(plain(self.org + self.offset as i64)),
            Expr::Start => Ok(plain(self.org)),
            Expr::Sym(name) => {
                let full = self.full_name(name);
                if let Some(s) = self.symbols.get(&full) {
                    Ok(Val { value: s.value, sym: None, has_label: s.is_label, unknown: false })
                } else if (self.is_extern)(name) {
                    Ok(Val { value: 0, sym: Some(name.clone()), has_label: true, unknown: false })
                } else if self.pass == 1 {
                    self.forward_refs.borrow_mut().insert(name.clone());
                    Ok(Val { value: 0, sym: None, has_label: true, unknown: true })
                } else {
                    Err(format!("undefined symbol '{}'", name))
                }
            }
            Expr::Neg(x) => {
                let v = self.eval(x)?;
                if v.sym.is_some() {
                    return Err("cannot negate an external symbol".to_string());
                }
                Ok(Val { value: v.value.wrapping_neg(), ..v })
            }
            Expr::Not(x) => {
                let v = self.eval(x)?;
                if v.sym.is_some() {
                    return Err("cannot complement an external symbol".to_string());
                }
                Ok(Val { value: !v.value, ..v })
            }
            Expr::Bin(op, a, b) => {
                let x = self.eval(a)?;
                let y = self.eval(b)?;
                let has_label = x.has_label || y.has_label;
                let unknown = x.unknown || y.unknown;
                let (sym, value) = match *op {
                    "+" => {
                        if x.sym.is_some() && y.sym.is_some() {
                            return Err("cannot add two external symbols".to_string());
                        }
                        (x.sym.or(y.sym), x.value.wrapping_add(y.value))
                    }
                    "-" => {
                        if y.sym.is_some() {
                            return Err("cannot subtract an external symbol".to_string());
                        }
                        (x.sym, x.value.wrapping_sub(y.value))
                    }
                    _ => {
                        if x.sym.is_some() || y.sym.is_some() {
                            return Err("external symbols only allow + and -".to_string());
                        }
                        let v = match *op {
                            "*" => x.value.wrapping_mul(y.value),
                            "/" => {
                                if y.value == 0 {
                                    return Err("division by zero".to_string());
                                }
                                x.value / y.value
                            }
                            "%" => {
                                if y.value == 0 {
                                    return Err("division by zero".to_string());
                                }
                                x.value % y.value
                            }
                            "<<" => x.value.wrapping_shl(y.value as u32),
                            ">>" => ((x.value as u64).wrapping_shr(y.value as u32)) as i64,
                            "&" => x.value & y.value,
                            "|" => x.value | y.value,
                            "^" => x.value ^ y.value,
                            other => return Err(format!("unknown operator {}", other)),
                        };
                        (None, v)
                    }
                };
                Ok(Val { value, sym, has_label, unknown })
            }
        }
    }

    fn emit(&mut self, bytes: &[u8]) {
        if self.pass == 2 {
            self.out.extend_from_slice(bytes);
        }
        self.offset += bytes.len();
    }

    fn emit_value(&mut self, v: i64, size: usize) -> R<()> {
        let ok = match size {
            1 => (-128..=255).contains(&v),
            2 => (-32768..=65535).contains(&v),
            4 => (i32::MIN as i64..=u32::MAX as i64).contains(&v),
            _ => true,
        };
        if !ok {
            return Err(format!("value {} does not fit in {} bytes", v, size));
        }
        let bytes = v.to_le_bytes();
        self.emit(&bytes[..size]);
        Ok(())
    }
}
