//! Type representation, record layouts, union layouts and named integer and floating-point types.

use super::ast::{Ctx, Space};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum IntKind {
    U8,
    U16,
    U32,
    U64,
    I32,
    I64,
    /// Big-endian storage types; they read and write as u16 and u32.
    U16Be,
    U32Be,
    I8,
    I16,
}

impl IntKind {
    pub fn bytes(self) -> u64 {
        match self {
            IntKind::U8 | IntKind::I8 => 1,
            IntKind::U16 | IntKind::U16Be | IntKind::I16 => 2,
            IntKind::U32 | IntKind::I32 | IntKind::U32Be => 4,
            IntKind::U64 | IntKind::I64 => 8,
        }
    }

    pub fn signed(self) -> bool {
        matches!(self, IntKind::I8 | IntKind::I16 | IntKind::I32 | IntKind::I64)
    }

    pub fn name(self) -> &'static str {
        match self {
            IntKind::U8 => "u8",
            IntKind::U16 => "u16",
            IntKind::U32 => "u32",
            IntKind::U64 => "u64",
            IntKind::I32 => "i32",
            IntKind::I64 => "i64",
            IntKind::U16Be => "u16be",
            IntKind::U32Be => "u32be",
            IntKind::I8 => "i8",
            IntKind::I16 => "i16",
        }
    }

    pub fn is_big_endian(self) -> bool {
        matches!(self, IntKind::U16Be | IntKind::U32Be)
    }

    /// The host-order type a big-endian storage type reads and writes as.
    pub fn view(self) -> IntKind {
        match self {
            IntKind::U16Be => IntKind::U16,
            IntKind::U32Be => IntKind::U32,
            other => other,
        }
    }

    pub fn from_name(s: &str) -> Option<IntKind> {
        match s {
            "u8" => Some(IntKind::U8),
            "u16" => Some(IntKind::U16),
            "u32" => Some(IntKind::U32),
            "u64" => Some(IntKind::U64),
            "i32" => Some(IntKind::I32),
            "i64" => Some(IntKind::I64),
            "u16be" => Some(IntKind::U16Be),
            "u32be" => Some(IntKind::U32Be),
            "i8" => Some(IntKind::I8),
            "i16" => Some(IntKind::I16),
            _ => None,
        }
    }

    /// Normalizes a 64-bit pattern to this kind: truncates and zero- or sign-extends.
    pub fn normalize(self, v: u64) -> u64 {
        match self {
            IntKind::U8 => v & 0xFF,
            IntKind::U16 | IntKind::U16Be => v & 0xFFFF,
            IntKind::U32 | IntKind::U32Be => v & 0xFFFF_FFFF,
            IntKind::U64 => v,
            IntKind::I32 => (v as u32 as i32) as i64 as u64,
            IntKind::I64 => v,
            IntKind::I8 => (v as u8 as i8) as i64 as u64,
            IntKind::I16 => (v as u16 as i16) as i64 as u64,
        }
    }

    /// Whether a literal written as a non-negative number fits this kind.
    pub fn fits_literal(self, v: u64) -> bool {
        match self {
            IntKind::U8 => v <= 0xFF,
            IntKind::U16 | IntKind::U16Be => v <= 0xFFFF,
            IntKind::U32 | IntKind::U32Be => v <= 0xFFFF_FFFF,
            IntKind::U64 => true,
            IntKind::I32 => v <= i32::MAX as u64 || (v as i64) < 0 && (v as i64) >= i32::MIN as i64,
            IntKind::I64 => true,
            IntKind::I8 => v <= i8::MAX as u64 || (v as i64) < 0 && (v as i64) >= i8::MIN as i64,
            IntKind::I16 => v <= i16::MAX as u64 || (v as i64) < 0 && (v as i64) >= i16::MIN as i64,
        }
    }
}

/// The IEEE 754 binary32 and binary64 formats (ADR 0111).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum FloatKind {
    F32,
    F64,
}

impl FloatKind {
    pub fn bytes(self) -> u64 {
        match self {
            FloatKind::F32 => 4,
            FloatKind::F64 => 8,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            FloatKind::F32 => "f32",
            FloatKind::F64 => "f64",
        }
    }

    pub fn from_name(s: &str) -> Option<FloatKind> {
        match s {
            "f32" => Some(FloatKind::F32),
            "f64" => Some(FloatKind::F64),
            _ => None,
        }
    }
}

/// The base of a named type: an integer kind or a floating-point kind.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Base {
    Int(IntKind),
    Float(FloatKind),
}

impl Base {
    pub fn bytes(self) -> u64 {
        match self {
            Base::Int(k) => k.bytes(),
            Base::Float(f) => f.bytes(),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProcSig {
    pub params: Vec<Type>,
    pub ret: Box<Type>,
    pub ctx: Ctx,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Type {
    Int(IntKind),
    /// An IEEE 754 value, kept as its bit pattern (ADR 0111).
    Float(FloatKind),
    Bool,
    Ptr(Space, Box<Type>),
    Str,
    Record(usize),
    Array(Box<Type>, u64),
    Proc(ProcSig),
    Unit,
    /// An integer or bool value that may not steer branches, indices or divisions.
    Secret(Box<Type>),
    /// A tagged union, indexing the union layouts.
    Union(usize),
    /// A named integer or floating-point type, indexing `Checked.named`; the base travels along so the helpers need no table.
    Named(usize, Base),
}

/// The plain integer types in `IntKind` order, so `plain()` can return a named type's base type by reference.
static INT_TYPES: [Type; 10] = [
    Type::Int(IntKind::U8),
    Type::Int(IntKind::U16),
    Type::Int(IntKind::U32),
    Type::Int(IntKind::U64),
    Type::Int(IntKind::I32),
    Type::Int(IntKind::I64),
    Type::Int(IntKind::U16Be),
    Type::Int(IntKind::U32Be),
    Type::Int(IntKind::I8),
    Type::Int(IntKind::I16),
];

/// The floating-point types in `FloatKind` order, for `plain()`.
static FLOAT_TYPES: [Type; 2] = [Type::Float(FloatKind::F32), Type::Float(FloatKind::F64)];

#[derive(Clone, Debug)]
pub struct FieldLayout {
    pub name: String,
    pub ty: Type,
    pub offset: u64,
}

#[derive(Clone, Debug)]
pub struct RecordLayout {
    pub name: String,
    pub fields: Vec<FieldLayout>,
    pub size: u64,
}

/// A union: the tag (`u64`, the case index) at offset 0, the payload at offset 8.
#[derive(Clone, Debug)]
pub struct UnionLayout {
    pub name: String,
    pub cases: Vec<(String, Option<Type>)>,
    pub size: u64,
}

/// Index of the built-in record behind `str`: `{ len: u64, bytes: [u8; 0] }`.
pub const STR_RECORD: usize = 0;

impl Type {
    pub fn u64() -> Type {
        Type::Int(IntKind::U64)
    }

    pub fn is_value(&self) -> bool {
        !matches!(self, Type::Record(_) | Type::Array(..) | Type::Unit | Type::Union(_)) && !self.is_big_endian()
    }

    /// The type a load through this storage type yields.
    pub fn view(&self) -> Type {
        match self {
            Type::Int(k) if k.is_big_endian() => Type::Int(k.view()),
            Type::Secret(t) => Type::Secret(Box::new(t.view())),
            other => other.clone(),
        }
    }

    pub fn is_big_endian(&self) -> bool {
        matches!(self.plain(), Type::Int(k) if k.is_big_endian())
    }

    pub fn int_kind(&self) -> Option<IntKind> {
        match self.plain() {
            Type::Int(k) => Some(*k),
            _ => None,
        }
    }

    pub fn is_int(&self) -> bool {
        matches!(self.plain(), Type::Int(_))
    }

    pub fn float_kind(&self) -> Option<FloatKind> {
        match self.plain() {
            Type::Float(f) => Some(*f),
            _ => None,
        }
    }

    pub fn is_float(&self) -> bool {
        matches!(self.plain(), Type::Float(_))
    }

    /// An integer or a floating-point type, the operands of arithmetic.
    pub fn is_number(&self) -> bool {
        self.is_int() || self.is_float()
    }

    /// The type without its `secret` label and without its name: a named type yields its base integer type.
    pub fn plain(&self) -> &Type {
        match self {
            Type::Secret(t) => t.plain(),
            Type::Named(_, Base::Int(k)) => &INT_TYPES[*k as usize],
            Type::Named(_, Base::Float(f)) => &FLOAT_TYPES[*f as usize],
            other => other,
        }
    }

    /// The type without its `secret` label; a named type keeps its name.
    pub fn unlabeled(&self) -> &Type {
        match self {
            Type::Secret(t) => t,
            other => other,
        }
    }

    pub fn is_secret(&self) -> bool {
        matches!(self, Type::Secret(_))
    }

    /// The plain type `t` with the `secret` label when `secret` holds.
    pub fn labeled(t: Type, secret: bool) -> Type {
        if secret && !t.is_secret() { Type::Secret(Box::new(t)) } else { t }
    }

    pub fn is_ptr(&self) -> bool {
        matches!(self, Type::Ptr(..) | Type::Str)
    }

    /// Size in memory in bytes.
    pub fn size(&self, records: &[RecordLayout], unions: &[UnionLayout]) -> u64 {
        match self {
            Type::Int(k) => k.bytes(),
            Type::Float(f) => f.bytes(),
            Type::Bool => 1,
            Type::Ptr(..) | Type::Str | Type::Proc(_) => 8,
            Type::Record(i) => records[*i].size,
            Type::Array(t, n) => t.size(records, unions) * n,
            Type::Unit => 0,
            Type::Secret(t) => t.size(records, unions),
            Type::Union(i) => unions[*i].size,
            Type::Named(_, b) => b.bytes(),
        }
    }

    /// Width of the load or store for a value type.
    pub fn width(&self) -> u64 {
        match self.plain() {
            Type::Int(k) => k.bytes(),
            Type::Float(f) => f.bytes(),
            Type::Bool => 1,
            _ => 8,
        }
    }

    pub fn display(&self, records: &[RecordLayout], unions: &[UnionLayout], named: &[(String, Base)]) -> String {
        self.display_with(records, unions, named, &[], &[], &[])
    }

    /// Like `display`, with the names of arenas for arena spaces and of lifetimes for contexts.
    pub fn display_with(
        &self,
        records: &[RecordLayout],
        unions: &[UnionLayout],
        named: &[(String, Base)],
        arenas: &[String],
        lifetimes: &[String],
        domains: &[String],
    ) -> String {
        let show = |t: &Type| t.display_with(records, unions, named, arenas, lifetimes, domains);
        match self {
            Type::Int(k) => k.name().to_string(),
            Type::Float(f) => f.name().to_string(),
            Type::Bool => "bool".to_string(),
            Type::Ptr(Space::Mem, t) => match t.as_ref() {
                Type::Secret(inner) => format!("secret@{}", show(inner)),
                _ => format!("@{}", show(t)),
            },
            Type::Ptr(Space::Arena(a), t) => {
                format!("{}@{}", arenas.get(*a).map(String::as_str).unwrap_or("arena"), show(t))
            }
            Type::Ptr(s, t) => format!("{}@{}", s.name(), show(t)),
            Type::Str => "str".to_string(),
            Type::Record(i) => records.get(*i).map(|r| r.name.clone()).unwrap_or_else(|| "record".to_string()),
            Type::Array(t, n) => format!("[{}; {}]", show(t), n),
            Type::Proc(sig) => {
                let params: Vec<String> = sig.params.iter().map(show).collect();
                let mut s = format!("proc({})", params.join(", "));
                if *sig.ret != Type::Unit {
                    s.push_str(&format!(" -> {}", show(&sig.ret)));
                }
                match sig.ctx {
                    Ctx::Any => {}
                    Ctx::Life(l) => s.push_str(&format!(" in {}", lifetimes.get(l).map(String::as_str).unwrap_or("lifetime"))),
                    Ctx::Domain(d) => s.push_str(&format!(" in {}", domains.get(d).map(String::as_str).unwrap_or("domain"))),
                    c => s.push_str(&format!(" in {}", c.name())),
                }
                s
            }
            Type::Unit => "unit".to_string(),
            Type::Secret(t) => format!("secret {}", show(t)),
            Type::Union(i) => unions.get(*i).map(|u| u.name.clone()).unwrap_or_else(|| "union".to_string()),
            Type::Named(i, _) => named.get(*i).map(|n| n.0.clone()).unwrap_or_else(|| "type".to_string()),
        }
    }
}
