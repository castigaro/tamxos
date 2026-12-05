//! Textual form of AArch64 instructions for listings, tests and error messages.

use super::types::*;

pub fn text(mn: Mn, ops: &[Operand]) -> String {
    let mut s = mn.name();
    for (i, o) in ops.iter().enumerate() {
        s.push_str(if i == 0 { " " } else { ", " });
        if mn == Mn::Fcmp && *o == Operand::Imm(0) {
            s.push_str("#0.0");
        } else {
            s.push_str(&operand_text(o));
        }
    }
    s
}

pub fn operand_text(o: &Operand) -> String {
    match o {
        Operand::Reg(r) => r.name(),
        Operand::FReg(f) => f.name(),
        Operand::Imm(v) => format!("#{}", num(*v)),
        Operand::Shift(k, a) => format!("{} #{}", k.name(), a),
        Operand::Extend(k, None) => k.name().to_string(),
        Operand::Extend(k, Some(a)) => format!("{} #{}", k.name(), a),
        Operand::Mem(m) => mem_text(m),
        Operand::Rel(t) => {
            if *t < 0 {
                format!("$-{}", num(-*t))
            } else {
                format!("$+{}", num(*t))
            }
        }
        Operand::Cond(c) => c.name().to_string(),
        Operand::SysReg(c) => sysreg_name(*c),
        Operand::PState(p) => p.name().to_string(),
        Operand::Barrier(b) => barrier_name(*b),
        Operand::SysOp(c) => match sysop_entry(*c) {
            Some(e) => e.0.to_string(),
            None => format!("#{}", c),
        },
    }
}

pub fn mem_text(m: &Mem) -> String {
    let b = m.base.name();
    match m.index {
        Index::Off(0) => format!("[{}]", b),
        Index::Off(v) => format!("[{}, #{}]", b, num(v)),
        Index::Pre(v) => format!("[{}, #{}]!", b, num(v)),
        Index::Post(v) => format!("[{}], #{}", b, num(v)),
        Index::Reg(r, k, a) => {
            let lsl = r.x && k == ExtendKind::Uxtx;
            let ext = if lsl { "lsl" } else { k.name() };
            match a {
                None if lsl => format!("[{}, {}]", b, r.name()),
                None => format!("[{}, {}, {}]", b, r.name(), ext),
                Some(a) => format!("[{}, {}, {} #{}]", b, r.name(), ext, a),
            }
        }
    }
}

fn num(v: i64) -> String {
    if (-9..=9).contains(&v) {
        v.to_string()
    } else if v < 0 {
        format!("-0x{:X}", v.unsigned_abs())
    } else {
        format!("0x{:X}", v)
    }
}
