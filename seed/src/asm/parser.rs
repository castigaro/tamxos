//! Line parser for the assembler dialect: labels, directives, instructions, expressions.

use super::lexer::{Tok, Token};
use crate::a64;
use crate::x86::{Reg, SReg, Width};

#[derive(Clone, Debug)]
pub enum Expr {
    Num(i64),
    Sym(String),
    Here,
    Start,
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Bin(&'static str, Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug)]
pub enum OperandAst {
    Reg(Reg),
    SReg(SReg),
    Cr(u8),
    Xmm(u8),
    Mem { size: Option<Width>, base: Option<Reg>, index: Option<(Reg, u8)>, rip: bool, disp: Option<Expr> },
    Imm(Expr),
    Far { seg: Expr, off: Expr, wide: bool },
    /// AArch64 operands: registers, `#expr`, a shift or extend name with an optional `#amount`, and memory.
    A64Reg(a64::Reg),
    A64FReg(a64::FReg),
    Hash(Expr),
    Mod(String, Option<Expr>),
    A64Mem { base: a64::Reg, off: Option<Expr>, index: Option<(a64::Reg, Option<(String, Option<Expr>)>)>, pre: bool, post: Option<Expr> },
}

#[derive(Clone, Debug)]
pub enum DataItem {
    Expr(Expr),
    Str(Vec<u8>),
}

#[derive(Clone, Debug)]
pub enum Item {
    Label(String),
    Instr { name: String, ops: Vec<OperandAst> },
    Data { size: usize, items: Vec<DataItem> },
    Times { count: Expr, item: Box<Item> },
    Org(Expr),
    Bits(Expr),
    Equ(String, Expr),
    Align(Expr),
}

#[derive(Clone, Debug)]
pub struct Line {
    pub no: usize,
    pub items: Vec<Item>,
}

/// Parses the tokens of a source; `a64` selects the AArch64 operands instead of the x86 ones.
pub fn parse(tokens: &[Token], a64: bool) -> Result<Vec<Line>, String> {
    let mut p = P { toks: tokens, pos: 0, a64 };
    let mut lines = Vec::new();
    while p.peek() != &Tok::Eof {
        let line = p.parse_line().map_err(|e| format!("line {}: {}", p.line(), e))?;
        if !line.items.is_empty() {
            lines.push(line);
        }
    }
    Ok(lines)
}

struct P<'a> {
    toks: &'a [Token],
    pos: usize,
    a64: bool,
}

type R<T> = Result<T, String>;

impl<'a> P<'a> {
    fn peek(&self) -> &Tok {
        &self.toks[self.pos].tok
    }

    fn peek_at(&self, n: usize) -> &Tok {
        let i = (self.pos + n).min(self.toks.len() - 1);
        &self.toks[i].tok
    }

    fn line(&self) -> usize {
        self.toks[self.pos.min(self.toks.len() - 1)].line
    }

    fn next(&mut self) -> Tok {
        let t = self.toks[self.pos].tok.clone();
        if self.pos < self.toks.len() - 1 {
            self.pos += 1;
        }
        t
    }

    fn eat(&mut self, p: &str) -> bool {
        if *self.peek() == Tok::Punct(punct_static(p)) {
            self.next();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, p: &str) -> R<()> {
        if self.eat(p) { Ok(()) } else { Err(format!("expected '{}', found {}", p, describe(self.peek()))) }
    }

    fn ident(&mut self) -> R<String> {
        match self.next() {
            Tok::Ident(s) => Ok(s),
            t => Err(format!("expected a name, found {}", describe(&t))),
        }
    }

    fn parse_line(&mut self) -> R<Line> {
        let no = self.line();
        let mut items = Vec::new();
        loop {
            match self.peek() {
                Tok::Newline => {
                    self.next();
                    break;
                }
                Tok::Eof => break,
                Tok::Ident(_) if self.peek_at(1) == &Tok::Punct(":") => {
                    let name = self.ident()?;
                    self.next();
                    items.push(Item::Label(name));
                }
                _ => {
                    items.push(self.parse_item()?);
                    match self.peek() {
                        Tok::Newline => {
                            self.next();
                        }
                        Tok::Eof => {}
                        t => return Err(format!("unexpected {} at end of line", describe(t))),
                    }
                    break;
                }
            }
        }
        Ok(Line { no, items })
    }

    fn parse_item(&mut self) -> R<Item> {
        let name = self.ident()?;
        match name.as_str() {
            "bits" => Ok(Item::Bits(self.parse_expr()?)),
            "org" => Ok(Item::Org(self.parse_expr()?)),
            "align" => Ok(Item::Align(self.parse_expr()?)),
            "db" | "dw" | "dd" | "dq" => {
                let size = match name.as_str() {
                    "db" => 1,
                    "dw" => 2,
                    "dd" => 4,
                    _ => 8,
                };
                let mut items = Vec::new();
                loop {
                    if let Tok::Str(s) = self.peek() {
                        items.push(DataItem::Str(s.clone()));
                        self.next();
                    } else {
                        items.push(DataItem::Expr(self.parse_expr()?));
                    }
                    if !self.eat(",") {
                        break;
                    }
                }
                Ok(Item::Data { size, items })
            }
            "times" => {
                let count = self.parse_expr()?;
                let item = self.parse_item()?;
                Ok(Item::Times { count, item: Box::new(item) })
            }
            "rep" | "lock" if !self.a64 => {
                let second = self.ident()?;
                let ops = self.parse_operands()?;
                Ok(Item::Instr { name: format!("{} {}", name, second), ops })
            }
            _ => {
                if self.peek() == &Tok::Ident("equ".to_string()) {
                    self.next();
                    return Ok(Item::Equ(name, self.parse_expr()?));
                }
                let ops = self.parse_operands()?;
                Ok(Item::Instr { name, ops })
            }
        }
    }

    fn parse_operands(&mut self) -> R<Vec<OperandAst>> {
        let mut ops = Vec::new();
        if matches!(self.peek(), Tok::Newline | Tok::Eof) {
            return Ok(ops);
        }
        loop {
            ops.push(if self.a64 { self.parse_operand_a64()? } else { self.parse_operand()? });
            if !self.eat(",") {
                break;
            }
        }
        Ok(ops)
    }

    fn parse_operand(&mut self) -> R<OperandAst> {
        let mut size = None;
        if let Tok::Ident(s) = self.peek() {
            if let Some(w) = Width::from_name(s) {
                size = Some(w);
                self.next();
            }
        }
        if self.peek() == &Tok::Punct("[") {
            return self.parse_mem(size);
        }
        if let Tok::Ident(s) = self.peek() {
            if let Some(r) = Reg::from_name(s) {
                self.next();
                return Ok(OperandAst::Reg(r));
            }
            if let Some(sr) = SReg::from_name(s) {
                self.next();
                return Ok(OperandAst::SReg(sr));
            }
            if let Some(n) = s.strip_prefix("cr").and_then(|d| d.parse::<u8>().ok()) {
                if n <= 4 && s.len() == 3 {
                    self.next();
                    return Ok(OperandAst::Cr(n));
                }
            }
            if let Some(n) = s.strip_prefix("xmm").and_then(|d| d.parse::<u8>().ok()) {
                if n <= 15 && s.len() == 3 + n.to_string().len() {
                    self.next();
                    return Ok(OperandAst::Xmm(n));
                }
            }
        }
        let e = self.parse_expr()?;
        if self.eat(":") {
            let off = self.parse_expr()?;
            let wide = size == Some(Width::B32);
            return Ok(OperandAst::Far { seg: e, off, wide });
        }
        if size.is_some() {
            return Err("a size keyword must be followed by a memory operand".to_string());
        }
        Ok(OperandAst::Imm(e))
    }

    fn parse_mem(&mut self, size: Option<Width>) -> R<OperandAst> {
        self.expect("[")?;
        let mut base: Option<Reg> = None;
        let mut index: Option<(Reg, u8)> = None;
        let mut rip = false;
        let mut disp: Option<Expr> = None;
        let mut negative = false;
        if matches!(self.peek(), Tok::Ident(s) if s == "rel")
            && !matches!(self.peek_at(1), Tok::Punct("]" | "+" | "-" | "*"))
        {
            self.next();
            rip = true;
        }
        loop {
            let reg_here = match self.peek() {
                Tok::Ident(s) => Reg::from_name(s),
                _ => None,
            };
            let is_rip = matches!(self.peek(), Tok::Ident(s) if s == "rip");
            let scaled_num = matches!((self.peek(), self.peek_at(1), self.peek_at(2)),
                (Tok::Num(_), Tok::Punct("*"), Tok::Ident(s)) if Reg::from_name(s).is_some());
            if let Some(r) = reg_here {
                if negative {
                    return Err("registers cannot be subtracted".to_string());
                }
                self.next();
                if self.eat("*") {
                    let scale = match self.next() {
                        Tok::Num(n) => n,
                        t => return Err(format!("expected a scale, found {}", describe(&t))),
                    };
                    if index.is_some() {
                        return Err("only one index register is allowed".to_string());
                    }
                    index = Some((r, scale as u8));
                } else if base.is_none() {
                    base = Some(r);
                } else if index.is_none() {
                    index = Some((r, 1));
                } else {
                    return Err("too many registers in address".to_string());
                }
            } else if scaled_num {
                if negative {
                    return Err("registers cannot be subtracted".to_string());
                }
                let scale = match self.next() {
                    Tok::Num(n) => n,
                    _ => unreachable!(),
                };
                self.next();
                let r = Reg::from_name(&self.ident()?).unwrap();
                if index.is_some() {
                    return Err("only one index register is allowed".to_string());
                }
                index = Some((r, scale as u8));
            } else if is_rip {
                if negative {
                    return Err("rip cannot be subtracted".to_string());
                }
                self.next();
                rip = true;
            } else {
                let mut e = self.parse_mul()?;
                if negative {
                    e = Expr::Neg(Box::new(e));
                }
                disp = Some(match disp {
                    None => e,
                    Some(d) => Expr::Bin("+", Box::new(d), Box::new(e)),
                });
            }
            if self.eat("+") {
                negative = false;
            } else if self.eat("-") {
                negative = true;
            } else {
                break;
            }
        }
        self.expect("]")?;
        if rip && base.is_some() {
            return Err("rip-relative addressing cannot have a base register".to_string());
        }
        Ok(OperandAst::Mem { size, base, index, rip, disp })
    }

    fn parse_operand_a64(&mut self) -> R<OperandAst> {
        if self.peek() == &Tok::Punct("[") {
            return self.parse_mem_a64();
        }
        if self.eat("#") {
            return Ok(OperandAst::Hash(self.parse_hash()?));
        }
        if let Tok::Ident(s) = self.peek() {
            let s = s.clone();
            if let Some(r) = a64::Reg::from_name(&s) {
                self.next();
                return Ok(OperandAst::A64Reg(r));
            }
            if let Some(f) = a64::FReg::from_name(&s) {
                self.next();
                return Ok(OperandAst::A64FReg(f));
            }
            if is_modifier(&s) {
                self.next();
                let amount = if self.eat("#") { Some(self.parse_expr()?) } else { None };
                return Ok(OperandAst::Mod(s, amount));
            }
        }
        Ok(OperandAst::Imm(self.parse_expr()?))
    }

    /// The expression after `#`; `#0.0` of fcmp is 0, since the lexer reads it as 0 and the name `.0`.
    fn parse_hash(&mut self) -> R<Expr> {
        let e = self.parse_expr()?;
        if matches!(e, Expr::Num(0)) && matches!(self.peek(), Tok::Ident(s) if s == ".0") {
            self.next();
        }
        Ok(e)
    }

    fn a64_reg_here(&self) -> Option<a64::Reg> {
        match self.peek() {
            Tok::Ident(s) => a64::Reg::from_name(s),
            _ => None,
        }
    }

    fn parse_mem_a64(&mut self) -> R<OperandAst> {
        self.expect("[")?;
        let base = self.a64_reg_here().ok_or_else(|| format!("expected a base register, found {}", describe(self.peek())))?;
        self.next();
        let mut off = None;
        let mut index = None;
        if self.eat(",") {
            if self.eat("#") {
                off = Some(self.parse_expr()?);
            } else {
                let r = self.a64_reg_here().ok_or_else(|| format!("expected '#' or an index register, found {}", describe(self.peek())))?;
                self.next();
                let mut ext = None;
                if self.eat(",") {
                    let name = self.ident()?;
                    if !is_modifier(&name) {
                        return Err(format!("expected an extend, found '{}'", name));
                    }
                    let amount = if self.eat("#") { Some(self.parse_expr()?) } else { None };
                    ext = Some((name, amount));
                }
                index = Some((r, ext));
            }
        }
        self.expect("]")?;
        let pre = self.eat("!");
        if pre && off.is_none() {
            return Err("writeback needs an offset".to_string());
        }
        let mut post = None;
        if !pre && off.is_none() && index.is_none() && self.peek() == &Tok::Punct(",") && self.peek_at(1) == &Tok::Punct("#") {
            self.next();
            self.next();
            post = Some(self.parse_expr()?);
        }
        Ok(OperandAst::A64Mem { base, off, index, pre, post })
    }

    pub fn parse_expr(&mut self) -> R<Expr> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> R<Expr> {
        let mut e = self.parse_xor()?;
        while self.eat("|") {
            let r = self.parse_xor()?;
            e = Expr::Bin("|", Box::new(e), Box::new(r));
        }
        Ok(e)
    }

    fn parse_xor(&mut self) -> R<Expr> {
        let mut e = self.parse_and()?;
        while self.eat("^") {
            let r = self.parse_and()?;
            e = Expr::Bin("^", Box::new(e), Box::new(r));
        }
        Ok(e)
    }

    fn parse_and(&mut self) -> R<Expr> {
        let mut e = self.parse_shift()?;
        while self.eat("&") {
            let r = self.parse_shift()?;
            e = Expr::Bin("&", Box::new(e), Box::new(r));
        }
        Ok(e)
    }

    fn parse_shift(&mut self) -> R<Expr> {
        let mut e = self.parse_add()?;
        loop {
            if self.eat("<<") {
                let r = self.parse_add()?;
                e = Expr::Bin("<<", Box::new(e), Box::new(r));
            } else if self.eat(">>") {
                let r = self.parse_add()?;
                e = Expr::Bin(">>", Box::new(e), Box::new(r));
            } else {
                return Ok(e);
            }
        }
    }

    fn parse_add(&mut self) -> R<Expr> {
        let mut e = self.parse_mul()?;
        loop {
            if self.eat("+") {
                let r = self.parse_mul()?;
                e = Expr::Bin("+", Box::new(e), Box::new(r));
            } else if self.eat("-") {
                let r = self.parse_mul()?;
                e = Expr::Bin("-", Box::new(e), Box::new(r));
            } else {
                return Ok(e);
            }
        }
    }

    fn parse_mul(&mut self) -> R<Expr> {
        let mut e = self.parse_unary()?;
        loop {
            let op = if self.eat("*") {
                "*"
            } else if self.eat("/") {
                "/"
            } else if self.eat("%") {
                "%"
            } else {
                return Ok(e);
            };
            let r = self.parse_unary()?;
            e = Expr::Bin(op, Box::new(e), Box::new(r));
        }
    }

    fn parse_unary(&mut self) -> R<Expr> {
        if self.eat("-") {
            return Ok(Expr::Neg(Box::new(self.parse_unary()?)));
        }
        if self.eat("~") {
            return Ok(Expr::Not(Box::new(self.parse_unary()?)));
        }
        if self.eat("+") {
            return self.parse_unary();
        }
        self.parse_atom()
    }

    fn parse_atom(&mut self) -> R<Expr> {
        match self.next() {
            Tok::Num(n) => Ok(Expr::Num(n)),
            Tok::Ident(s) => Ok(Expr::Sym(s)),
            Tok::Here => Ok(Expr::Here),
            Tok::Start => Ok(Expr::Start),
            Tok::Punct("(") => {
                let e = self.parse_expr()?;
                self.expect(")")?;
                Ok(e)
            }
            t => Err(format!("expected an expression, found {}", describe(&t))),
        }
    }
}

fn punct_static(p: &str) -> &'static str {
    match p {
        "<<" => "<<",
        ">>" => ">>",
        "+" => "+",
        "-" => "-",
        "*" => "*",
        "/" => "/",
        "%" => "%",
        "&" => "&",
        "|" => "|",
        "^" => "^",
        "~" => "~",
        "(" => "(",
        ")" => ")",
        "[" => "[",
        "]" => "]",
        "," => ",",
        ":" => ":",
        "#" => "#",
        "!" => "!",
        _ => "?",
    }
}

/// The shift and extend names, which the AArch64 dialect reserves.
fn is_modifier(s: &str) -> bool {
    matches!(s, "lsl" | "lsr" | "asr" | "ror" | "uxtb" | "uxth" | "uxtw" | "uxtx" | "sxtb" | "sxth" | "sxtw" | "sxtx")
}

fn describe(t: &Tok) -> String {
    match t {
        Tok::Ident(s) => format!("'{}'", s),
        Tok::Num(n) => format!("number {}", n),
        Tok::Str(_) => "a string".to_string(),
        Tok::Punct(p) => format!("'{}'", p),
        Tok::Here => "'$'".to_string(),
        Tok::Start => "'$$'".to_string(),
        Tok::Newline => "end of line".to_string(),
        Tok::Eof => "end of file".to_string(),
    }
}
