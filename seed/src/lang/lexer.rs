//! Tokenizer for TamXL; newlines are statement separators outside parentheses and brackets.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kw {
    Use,
    Proc,
    Asm,
    Record,
    Static,
    Const,
    Var,
    In,
    Trust,
    As,
    If,
    Then,
    Elif,
    Else,
    While,
    Do,
    Loop,
    For,
    Break,
    Continue,
    Return,
    End,
    And,
    Or,
    Not,
    Xor,
    True,
    False,
    Embed,
    Align,
    Sizeof,
    Handler,
    Secret,
    Union,
    Match,
    Case,
    Is,
    Type,
    Arena,
}

const KEYWORDS: [(&str, Kw); 39] = [
    ("use", Kw::Use),
    ("proc", Kw::Proc),
    ("asm", Kw::Asm),
    ("record", Kw::Record),
    ("static", Kw::Static),
    ("const", Kw::Const),
    ("var", Kw::Var),
    ("in", Kw::In),
    ("trust", Kw::Trust),
    ("as", Kw::As),
    ("if", Kw::If),
    ("then", Kw::Then),
    ("elif", Kw::Elif),
    ("else", Kw::Else),
    ("while", Kw::While),
    ("do", Kw::Do),
    ("loop", Kw::Loop),
    ("for", Kw::For),
    ("break", Kw::Break),
    ("continue", Kw::Continue),
    ("return", Kw::Return),
    ("end", Kw::End),
    ("and", Kw::And),
    ("or", Kw::Or),
    ("not", Kw::Not),
    ("xor", Kw::Xor),
    ("true", Kw::True),
    ("false", Kw::False),
    ("embed", Kw::Embed),
    ("align", Kw::Align),
    ("sizeof", Kw::Sizeof),
    ("handler", Kw::Handler),
    ("secret", Kw::Secret),
    ("union", Kw::Union),
    ("match", Kw::Match),
    ("case", Kw::Case),
    ("is", Kw::Is),
    ("type", Kw::Type),
    ("arena", Kw::Arena),
];

impl Kw {
    pub fn name(self) -> &'static str {
        KEYWORDS.iter().find(|(_, k)| *k == self).map(|(n, _)| *n).unwrap_or("?")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(String),
    Int(u64),
    /// A floating-point literal in both formats (ADR 0111).
    Float(super::float::FloatLit),
    Str(Vec<u8>),
    Char(u8),
    Kw(Kw),
    Punct(&'static str),
    /// Raw body of an `asm proc`, captured up to the closing `end` line.
    AsmBody(String),
    Newline,
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub line: u32,
}

/// Longest first: `<<=` before `<<` and `<=`, `..=` before `..`, `+=` before `+`; `xor=` comes from the word `xor`.
const PUNCTS: [&str; 40] = [
    "<<=", ">>=", "..=", "->", "<-", "..", "==", "!=", "<=", ">=", "<<", ">>", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "+", "-", "*",
    "/", "%", "&", "|", "~", "^", "@", "(", ")", "[", "]", ",", ":", ";", ".", "=", "<", ">",
];

pub fn lex(src: &str) -> Result<Vec<Token>, String> {
    let b = src.as_bytes();
    let mut toks: Vec<Token> = Vec::new();
    let mut i = 0usize;
    let mut line = 1u32;
    let mut depth = 0i32;
    let mut at_line_start = true;
    let mut asm_header = false;
    while i < b.len() {
        let c = b[i];
        if c == b'\n' {
            if asm_header {
                let (body, next, lines) = capture_asm_body(src, i + 1)?;
                toks.push(Token { tok: Tok::Newline, line });
                toks.push(Token { tok: Tok::AsmBody(body), line: line + 1 });
                line += lines;
                toks.push(Token { tok: Tok::Kw(Kw::End), line });
                toks.push(Token { tok: Tok::Newline, line });
                // The line feed that closes the end line was consumed with the body, so it counts here.
                if b[next - 1] == b'\n' {
                    line += 1;
                }
                i = next;
                asm_header = false;
                at_line_start = true;
                continue;
            }
            if depth == 0 {
                toks.push(Token { tok: Tok::Newline, line });
            }
            line += 1;
            i += 1;
            at_line_start = true;
            continue;
        }
        if c == b' ' || c == b'\t' || c == b'\r' {
            i += 1;
            continue;
        }
        if c == b'-' && i + 1 < b.len() && b[i + 1] == b'-' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let was_line_start = at_line_start;
        at_line_start = false;
        if c.is_ascii_digit() {
            let start = i;
            if let Some(end) = float_end(b, i) {
                i = end;
                if i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                        i += 1;
                    }
                    return Err(format!("line {}: bad number {}", line, &src[start..i]));
                }
                let text: String = src[start..i].chars().filter(|c| *c != '_').collect();
                if text.starts_with("0x") && !text.contains(['p', 'P']) {
                    return Err(format!("line {}: a hexadecimal floating-point literal needs an exponent p", line));
                }
                let lit = super::float::literal(&text).ok_or_else(|| format!("line {}: bad number {}", line, &src[start..i]))?;
                toks.push(Token { tok: Tok::Float(lit), line });
                continue;
            }
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let text = &src[start..i];
            let v = crate::asm_number(text).ok_or_else(|| format!("line {}: bad number {}", line, text))?;
            toks.push(Token { tok: Tok::Int(v as u64), line });
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let word = &src[start..i];
            if let Some((_, kw)) = KEYWORDS.iter().find(|(n, _)| *n == word) {
                if *kw == Kw::Asm && was_line_start {
                    asm_header = true;
                }
                // `xor=` is one token when `=` follows the word directly and starts no `==`.
                if *kw == Kw::Xor && b.get(i) == Some(&b'=') && b.get(i + 1) != Some(&b'=') {
                    toks.push(Token { tok: Tok::Punct("xor="), line });
                    i += 1;
                    continue;
                }
                toks.push(Token { tok: Tok::Kw(*kw), line });
            } else {
                toks.push(Token { tok: Tok::Ident(word.to_string()), line });
            }
        } else if c == b'\'' {
            let (bytes, next) = crate::asm_quoted(b, i, b'\'').map_err(|e| format!("line {}: {}", line, e))?;
            if bytes.len() != 1 {
                return Err(format!("line {}: character literal must hold one byte", line));
            }
            toks.push(Token { tok: Tok::Char(bytes[0]), line });
            i = next;
        } else if c == b'"' {
            let (bytes, next) = crate::asm_quoted(b, i, b'"').map_err(|e| format!("line {}: {}", line, e))?;
            toks.push(Token { tok: Tok::Str(bytes), line });
            i = next;
        } else {
            let mut matched = false;
            for p in PUNCTS {
                if src[i..].starts_with(p) {
                    match p {
                        "(" | "[" => depth += 1,
                        ")" | "]" => depth -= 1,
                        _ => {}
                    }
                    toks.push(Token { tok: Tok::Punct(p), line });
                    i += p.len();
                    matched = true;
                    break;
                }
            }
            if !matched {
                return Err(format!("line {}: unexpected character {:?}", line, c as char));
            }
        }
    }
    toks.push(Token { tok: Tok::Newline, line });
    toks.push(Token { tok: Tok::Eof, line });
    Ok(toks)
}

/// The end of a floating-point literal at `b[i]`, or `None` when the number there is an integer: a point needs a digit after it, an exponent `e` a digit or a sign and a digit, and a `0x` literal is one only with a point or `p`.
fn float_end(b: &[u8], i: usize) -> Option<usize> {
    let at = |j: usize| b.get(j).copied().unwrap_or(0);
    if at(i) == b'0' && at(i + 1) == b'x' {
        let mut j = i + 2;
        while at(j).is_ascii_hexdigit() || at(j) == b'_' {
            j += 1;
        }
        let mut float = false;
        if at(j) == b'.' && at(j + 1).is_ascii_hexdigit() {
            j += 1;
            while at(j).is_ascii_hexdigit() || at(j) == b'_' {
                j += 1;
            }
            float = true;
        }
        if at(j) == b'p' || at(j) == b'P' {
            j += 1;
            if at(j) == b'+' || at(j) == b'-' {
                j += 1;
            }
            while at(j).is_ascii_digit() {
                j += 1;
            }
            return Some(j);
        }
        return if float { Some(j) } else { None };
    }
    let mut j = i;
    while at(j).is_ascii_digit() || at(j) == b'_' {
        j += 1;
    }
    let mut float = false;
    if at(j) == b'.' && at(j + 1).is_ascii_digit() {
        j += 1;
        while at(j).is_ascii_digit() || at(j) == b'_' {
            j += 1;
        }
        float = true;
    }
    let sign = at(j + 1) == b'+' || at(j + 1) == b'-';
    if (at(j) == b'e' || at(j) == b'E') && (at(j + 1).is_ascii_digit() || (sign && at(j + 2).is_ascii_digit())) {
        j += if sign { 2 } else { 1 };
        while at(j).is_ascii_digit() {
            j += 1;
        }
        float = true;
    }
    if float { Some(j) } else { None }
}

/// Collects raw lines starting at byte `from` until a line that is exactly `end`; returns the body, the index after that line and the lines counted including it.
fn capture_asm_body(src: &str, from: usize) -> Result<(String, usize, u32), String> {
    let mut body = String::new();
    let mut pos = from;
    let mut lines = 0u32;
    while pos <= src.len() {
        let rest = &src[pos..];
        let (text, consumed) = match rest.find('\n') {
            Some(n) => (&rest[..n], n + 1),
            None => (rest, rest.len()),
        };
        lines += 1;
        if text.trim() == "end" {
            return Ok((body, pos + consumed, lines));
        }
        body.push_str(text);
        body.push('\n');
        if consumed == 0 {
            break;
        }
        pos += consumed;
    }
    Err("asm proc without a closing 'end' line".to_string())
}
