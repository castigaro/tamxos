//! The WebAssembly module writer: types, imports, functions, table, memory, globals, exports, elements, data and names in the binary format (ADR 0158).

pub mod code;

pub use code::Code;

/// A value type of the binary format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValType {
    I32,
    I64,
    F32,
    F64,
}

impl ValType {
    pub fn byte(self) -> u8 {
        match self {
            ValType::I32 => 0x7F,
            ValType::I64 => 0x7E,
            ValType::F32 => 0x7D,
            ValType::F64 => 0x7C,
        }
    }
}

/// A function type: parameters and results.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FuncType {
    pub params: Vec<ValType>,
    pub results: Vec<ValType>,
}

/// A function of the module: its type, its locals in runs of one type and its body without the closing `end`.
#[derive(Clone, Debug)]
pub struct Func {
    pub ty: u32,
    pub locals: Vec<(u32, ValType)>,
    pub body: Vec<u8>,
}

/// What an export names.
#[derive(Clone, Copy, Debug)]
pub enum ExportKind {
    Func(u32),
    Memory(u32),
    Global(u32),
}

/// A global with its constant initial value.
#[derive(Clone, Debug)]
pub struct Global {
    pub ty: ValType,
    pub mutable: bool,
    pub init: i64,
}

/// A module, written by `encode`.
#[derive(Clone, Debug, Default)]
pub struct Module {
    pub types: Vec<FuncType>,
    /// Imported functions: module, name and type.
    pub imports: Vec<(String, String, u32)>,
    pub funcs: Vec<Func>,
    /// The function table's size; its entries come from `elements`.
    pub table: Option<u32>,
    /// The memory in pages: minimum, maximum and whether it is shared.
    pub memory: Option<(u32, u32, bool)>,
    pub globals: Vec<Global>,
    pub exports: Vec<(String, ExportKind)>,
    /// Active element segments of table 0: the first slot and the function indices.
    pub elements: Vec<(u32, Vec<u32>)>,
    /// Active data segments of memory 0: the address and the bytes.
    pub data: Vec<(u32, Vec<u8>)>,
    /// Names of functions for the custom section `name`, by function index.
    pub names: Vec<(u32, String)>,
}

/// Appends an unsigned LEB128 number.
pub fn uleb(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let b = (v & 0x7F) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

/// Appends a signed LEB128 number.
pub fn sleb(out: &mut Vec<u8>, mut v: i64) {
    loop {
        let b = (v & 0x7F) as u8;
        v >>= 7;
        let done = (v == 0 && b & 0x40 == 0) || (v == -1 && b & 0x40 != 0);
        if done {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

fn name(out: &mut Vec<u8>, s: &str) {
    uleb(out, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
}

fn section(out: &mut Vec<u8>, id: u8, body: &[u8]) {
    out.push(id);
    uleb(out, body.len() as u64);
    out.extend_from_slice(body);
}

/// A constant expression for a global's initial value.
fn const_expr(out: &mut Vec<u8>, ty: ValType, v: i64) {
    match ty {
        ValType::I32 => {
            out.push(0x41);
            sleb(out, v as i32 as i64);
        }
        ValType::I64 => {
            out.push(0x42);
            sleb(out, v);
        }
        ValType::F32 => {
            out.push(0x43);
            out.extend_from_slice(&(v as u32).to_le_bytes());
        }
        ValType::F64 => {
            out.push(0x44);
            out.extend_from_slice(&(v as u64).to_le_bytes());
        }
    }
    out.push(0x0B);
}

impl Module {
    /// Returns the index of a function type, adding it when it is new.
    pub fn type_index(&mut self, params: &[ValType], results: &[ValType]) -> u32 {
        let t = FuncType { params: params.to_vec(), results: results.to_vec() };
        match self.types.iter().position(|x| *x == t) {
            Some(i) => i as u32,
            None => {
                self.types.push(t);
                (self.types.len() - 1) as u32
            }
        }
    }

    /// Writes the module in the binary format, version 1.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = b"\0asm".to_vec();
        out.extend_from_slice(&1u32.to_le_bytes());
        let mut s = Vec::new();
        uleb(&mut s, self.types.len() as u64);
        for t in &self.types {
            s.push(0x60);
            uleb(&mut s, t.params.len() as u64);
            s.extend(t.params.iter().map(|v| v.byte()));
            uleb(&mut s, t.results.len() as u64);
            s.extend(t.results.iter().map(|v| v.byte()));
        }
        section(&mut out, 1, &s);
        if !self.imports.is_empty() {
            let mut s = Vec::new();
            uleb(&mut s, self.imports.len() as u64);
            for (m, n, t) in &self.imports {
                name(&mut s, m);
                name(&mut s, n);
                s.push(0x00);
                uleb(&mut s, *t as u64);
            }
            section(&mut out, 2, &s);
        }
        let mut s = Vec::new();
        uleb(&mut s, self.funcs.len() as u64);
        for f in &self.funcs {
            uleb(&mut s, f.ty as u64);
        }
        section(&mut out, 3, &s);
        if let Some(size) = self.table {
            let mut s = vec![1, 0x70, 0x01];
            uleb(&mut s, size as u64);
            uleb(&mut s, size as u64);
            section(&mut out, 4, &s);
        }
        if let Some((min, max, shared)) = self.memory {
            let mut s = vec![1, if shared { 0x03 } else { 0x01 }];
            uleb(&mut s, min as u64);
            uleb(&mut s, max as u64);
            section(&mut out, 5, &s);
        }
        if !self.globals.is_empty() {
            let mut s = Vec::new();
            uleb(&mut s, self.globals.len() as u64);
            for g in &self.globals {
                s.push(g.ty.byte());
                s.push(g.mutable as u8);
                const_expr(&mut s, g.ty, g.init);
            }
            section(&mut out, 6, &s);
        }
        let mut s = Vec::new();
        uleb(&mut s, self.exports.len() as u64);
        for (n, k) in &self.exports {
            name(&mut s, n);
            let (kind, idx) = match k {
                ExportKind::Func(i) => (0, *i),
                ExportKind::Memory(i) => (2, *i),
                ExportKind::Global(i) => (3, *i),
            };
            s.push(kind);
            uleb(&mut s, idx as u64);
        }
        section(&mut out, 7, &s);
        if !self.elements.is_empty() {
            let mut s = Vec::new();
            uleb(&mut s, self.elements.len() as u64);
            for (at, funcs) in &self.elements {
                s.push(0x00);
                const_expr(&mut s, ValType::I32, *at as i64);
                uleb(&mut s, funcs.len() as u64);
                for f in funcs {
                    uleb(&mut s, *f as u64);
                }
            }
            section(&mut out, 9, &s);
        }
        if !self.data.is_empty() {
            let mut s = Vec::new();
            uleb(&mut s, self.data.len() as u64);
            section(&mut out, 12, &s);
        }
        let mut s = Vec::new();
        uleb(&mut s, self.funcs.len() as u64);
        for f in &self.funcs {
            let mut body = Vec::new();
            uleb(&mut body, f.locals.len() as u64);
            for (n, t) in &f.locals {
                uleb(&mut body, *n as u64);
                body.push(t.byte());
            }
            body.extend_from_slice(&f.body);
            body.push(0x0B);
            uleb(&mut s, body.len() as u64);
            s.extend_from_slice(&body);
        }
        section(&mut out, 10, &s);
        if !self.data.is_empty() {
            let mut s = Vec::new();
            uleb(&mut s, self.data.len() as u64);
            for (at, bytes) in &self.data {
                s.push(0x00);
                const_expr(&mut s, ValType::I32, *at as i64);
                uleb(&mut s, bytes.len() as u64);
                s.extend_from_slice(bytes);
            }
            section(&mut out, 11, &s);
        }
        if !self.names.is_empty() {
            let mut s = Vec::new();
            name(&mut s, "name");
            let mut sub = Vec::new();
            uleb(&mut sub, self.names.len() as u64);
            for (i, n) in &self.names {
                uleb(&mut sub, *i as u64);
                name(&mut sub, n);
            }
            s.push(1);
            uleb(&mut s, sub.len() as u64);
            s.extend_from_slice(&sub);
            section(&mut out, 0, &s);
        }
        out
    }
}

/// Splits the bytes from `base` on into data segments at runs of at least `gap` zero bytes, without leading and trailing zeros.
pub fn data_segments(bytes: &[u8], base: u32, gap: usize) -> Vec<(u32, Vec<u8>)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i] == 0 {
            i += 1;
        }
        if i == bytes.len() {
            break;
        }
        let start = i;
        let mut end = i;
        let mut zeros = 0;
        while i < bytes.len() && zeros < gap {
            if bytes[i] == 0 {
                zeros += 1;
            } else {
                zeros = 0;
                end = i + 1;
            }
            i += 1;
        }
        out.push((base + start as u32, bytes[start..end].to_vec()));
        i = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leb128_numbers() {
        let enc = |v: i64| {
            let mut o = Vec::new();
            sleb(&mut o, v);
            o
        };
        assert_eq!(enc(0), [0x00]);
        assert_eq!(enc(63), [0x3F]);
        assert_eq!(enc(64), [0xC0, 0x00]);
        assert_eq!(enc(-1), [0x7F]);
        assert_eq!(enc(-64), [0x40]);
        assert_eq!(enc(-65), [0xBF, 0x7F]);
        assert_eq!(enc(i64::MIN).len(), 10);
        let mut o = Vec::new();
        uleb(&mut o, 624485);
        assert_eq!(o, [0xE5, 0x8E, 0x26]);
    }

    #[test]
    fn an_empty_module_and_one_with_a_function() {
        assert_eq!(Module::default().encode(), b"\0asm\x01\0\0\0\x01\x01\0\x03\x01\0\x07\x01\0\x0A\x01\0");
        let mut m = Module::default();
        let t = m.type_index(&[], &[ValType::I64]);
        assert_eq!(m.type_index(&[], &[ValType::I64]), t);
        m.funcs.push(Func { ty: t, locals: vec![], body: vec![0x42, 0x07] });
        m.exports.push(("seven".to_string(), ExportKind::Func(0)));
        let bytes = m.encode();
        assert_eq!(&bytes[8..], b"\x01\x05\x01\x60\x00\x01\x7E\x03\x02\x01\x00\x07\x09\x01\x05seven\x00\x00\x0A\x06\x01\x04\x00\x42\x07\x0B");
    }

    #[test]
    fn data_is_cut_at_long_runs_of_zeros() {
        let mut b = vec![0u8; 10];
        b.extend_from_slice(&[1, 2, 0, 3]);
        b.extend_from_slice(&[0; 20]);
        b.push(9);
        b.extend_from_slice(&[0; 5]);
        assert_eq!(data_segments(&b, 100, 8), vec![(110, vec![1, 2, 0, 3]), (134, vec![9])]);
        assert_eq!(data_segments(&b, 100, 64), vec![(110, b[10..35].to_vec())]);
        assert!(data_segments(&[0; 9], 0, 4).is_empty());
    }
}
