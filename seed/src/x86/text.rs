//! Textual form of instructions for listings, golden tests and error messages.

use super::types::*;

pub fn text(mn: Mn, ops: &[Operand]) -> String {
    let mut s = mn.name();
    for (i, o) in ops.iter().enumerate() {
        s.push_str(if i == 0 { " " } else { ", " });
        s.push_str(&operand_text(o));
    }
    s
}

pub fn operand_text(o: &Operand) -> String {
    match o {
        Operand::Reg(r) => r.name(),
        Operand::Mem(m) => mem_text(m),
        Operand::Imm(i) => num(i.value),
        Operand::Rel(t) => {
            if *t < 0 {
                format!("$-{}", num(-*t))
            } else {
                format!("$+{}", num(*t))
            }
        }
        Operand::Far { seg, off, .. } => format!("0x{:X}:0x{:X}", seg, off),
        Operand::SReg(s) => s.name().to_string(),
        Operand::Cr(n) => format!("cr{}", n),
        Operand::Xmm(n) => format!("xmm{}", n),
    }
}

pub fn mem_text(m: &Mem) -> String {
    let mut s = String::new();
    if let Some(w) = m.size {
        s.push_str(w.name());
        s.push(' ');
    }
    s.push('[');
    let mut parts: Vec<String> = Vec::new();
    match m.base {
        Base::Reg(r) => parts.push(r.name()),
        Base::Rip => parts.push("rip".to_string()),
        Base::None => {}
    }
    if let Some(i) = m.index {
        if m.scale > 1 {
            parts.push(format!("{}*{}", i.name(), m.scale));
        } else {
            parts.push(i.name());
        }
    }
    s.push_str(&parts.join("+"));
    if m.disp != 0 || parts.is_empty() {
        if m.disp < 0 {
            s.push('-');
            s.push_str(&num(-m.disp));
        } else {
            if !parts.is_empty() {
                s.push('+');
            }
            s.push_str(&num(m.disp));
        }
    }
    s.push(']');
    s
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
