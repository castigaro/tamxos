//! Tokenizer for the assembler dialect.

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(String),
    Num(i64),
    Str(Vec<u8>),
    Punct(&'static str),
    Here,
    Start,
    Newline,
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub line: usize,
}

const PUNCTS: [&str; 18] = ["<<", ">>", "+", "-", "*", "/", "%", "&", "|", "^", "~", "(", ")", "[", "]", ",", "#", "!"];

pub fn lex(src: &str) -> Result<Vec<Token>, String> {
    let b = src.as_bytes();
    let mut toks = Vec::new();
    let mut i = 0;
    let mut line = 1;
    while i < b.len() {
        let c = b[i];
        if c == b'\n' {
            toks.push(Token { tok: Tok::Newline, line });
            line += 1;
            i += 1;
        } else if c == b' ' || c == b'\t' || c == b'\r' {
            i += 1;
        } else if c == b'-' && i + 1 < b.len() && b[i + 1] == b'-' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if c == b'$' {
            if i + 1 < b.len() && b[i + 1] == b'$' {
                toks.push(Token { tok: Tok::Start, line });
                i += 2;
            } else {
                toks.push(Token { tok: Tok::Here, line });
                i += 1;
            }
        } else if c == b':' {
            toks.push(Token { tok: Tok::Punct(":"), line });
            i += 1;
        } else if c.is_ascii_digit() {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let text = &src[start..i];
            let v = parse_number(text).ok_or_else(|| format!("line {}: bad number {}", line, text))?;
            toks.push(Token { tok: Tok::Num(v), line });
        } else if c.is_ascii_alphabetic() || c == b'_' || c == b'.' {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'.') {
                i += 1;
            }
            toks.push(Token { tok: Tok::Ident(src[start..i].to_string()), line });
        } else if c == b'\'' {
            let (bytes, next) = read_quoted(b, i, b'\'').map_err(|e| format!("line {}: {}", line, e))?;
            if bytes.len() != 1 {
                return Err(format!("line {}: character literal must hold one byte", line));
            }
            toks.push(Token { tok: Tok::Num(bytes[0] as i64), line });
            i = next;
        } else if c == b'"' {
            let (bytes, next) = read_quoted(b, i, b'"').map_err(|e| format!("line {}: {}", line, e))?;
            toks.push(Token { tok: Tok::Str(bytes), line });
            i = next;
        } else {
            let mut matched = false;
            for p in PUNCTS {
                if src[i..].starts_with(p) {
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

/// Parses decimal, hex (`0x`), binary (`0b`) literals with optional `_` separators.
pub fn parse_number(text: &str) -> Option<i64> {
    let clean: String = text.chars().filter(|c| *c != '_').collect();
    let (digits, radix) = if let Some(h) = clean.strip_prefix("0x") {
        (h.to_string(), 16)
    } else if let Some(bin) = clean.strip_prefix("0b") {
        (bin.to_string(), 2)
    } else {
        (clean.clone(), 10)
    };
    if digits.is_empty() {
        return None;
    }
    u64::from_str_radix(&digits, radix).ok().map(|v| v as i64)
}

/// Reads a quoted literal starting at `b[i]` and returns its bytes and the index after the closing quote.
pub fn read_quoted(b: &[u8], i: usize, quote: u8) -> Result<(Vec<u8>, usize), String> {
    let mut out = Vec::new();
    let mut j = i + 1;
    loop {
        if j >= b.len() || b[j] == b'\n' {
            return Err("unterminated literal".to_string());
        }
        let c = b[j];
        if c == quote {
            return Ok((out, j + 1));
        }
        if c == b'\\' {
            j += 1;
            if j >= b.len() {
                return Err("unterminated escape".to_string());
            }
            match b[j] {
                b'n' => out.push(b'\n'),
                b'r' => out.push(b'\r'),
                b't' => out.push(b'\t'),
                b'0' => out.push(0),
                b'\\' => out.push(b'\\'),
                b'\'' => out.push(b'\''),
                b'"' => out.push(b'"'),
                b'x' => {
                    if j + 2 >= b.len() {
                        return Err("bad \\x escape".to_string());
                    }
                    let hex = std::str::from_utf8(&b[j + 1..j + 3]).map_err(|_| "bad \\x escape".to_string())?;
                    let v = u8::from_str_radix(hex, 16).map_err(|_| "bad \\x escape".to_string())?;
                    out.push(v);
                    j += 2;
                }
                other => return Err(format!("unknown escape \\{}", other as char)),
            }
            j += 1;
        } else {
            out.push(c);
            j += 1;
        }
    }
}
