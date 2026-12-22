//! A function body under construction: one method per instruction of the binary format that the wasm32 emitter uses.

use super::{sleb, uleb};

/// The block type of `block`, `loop` and `if` without a result.
const EMPTY: u8 = 0x40;

/// Memory access instructions: the opcode and the natural alignment as a power of two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemOp {
    I32Load,
    I64Load,
    I64Load8S,
    I64Load8U,
    I64Load16S,
    I64Load16U,
    I64Load32S,
    I64Load32U,
    I32Store,
    I64Store,
    I64Store8,
    I64Store16,
    I64Store32,
}

impl MemOp {
    fn code(self) -> (u8, u8) {
        match self {
            MemOp::I32Load => (0x28, 2),
            MemOp::I64Load => (0x29, 3),
            MemOp::I64Load8S => (0x30, 0),
            MemOp::I64Load8U => (0x31, 0),
            MemOp::I64Load16S => (0x32, 1),
            MemOp::I64Load16U => (0x33, 1),
            MemOp::I64Load32S => (0x34, 2),
            MemOp::I64Load32U => (0x35, 2),
            MemOp::I32Store => (0x36, 2),
            MemOp::I64Store => (0x37, 3),
            MemOp::I64Store8 => (0x3C, 0),
            MemOp::I64Store16 => (0x3D, 1),
            MemOp::I64Store32 => (0x3E, 2),
        }
    }
}

/// The 64-bit atomic instructions behind the prefix 0xFE.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Atomic {
    Load,
    Store,
    Add,
    Xchg,
    Cmpxchg,
}

#[derive(Clone, Debug, Default)]
pub struct Code {
    pub bytes: Vec<u8>,
}

impl Code {
    pub fn op(&mut self, b: u8) -> &mut Self {
        self.bytes.push(b);
        self
    }

    fn idx(&mut self, op: u8, i: u32) -> &mut Self {
        self.bytes.push(op);
        uleb(&mut self.bytes, i as u64);
        self
    }

    pub fn local_get(&mut self, i: u32) -> &mut Self {
        self.idx(0x20, i)
    }

    pub fn local_set(&mut self, i: u32) -> &mut Self {
        self.idx(0x21, i)
    }

    pub fn local_tee(&mut self, i: u32) -> &mut Self {
        self.idx(0x22, i)
    }

    pub fn global_get(&mut self, i: u32) -> &mut Self {
        self.idx(0x23, i)
    }

    pub fn global_set(&mut self, i: u32) -> &mut Self {
        self.idx(0x24, i)
    }

    pub fn call(&mut self, f: u32) -> &mut Self {
        self.idx(0x10, f)
    }

    pub fn call_indirect(&mut self, ty: u32) -> &mut Self {
        self.idx(0x11, ty);
        self.bytes.push(0);
        self
    }

    pub fn br(&mut self, depth: u32) -> &mut Self {
        self.idx(0x0C, depth)
    }

    pub fn br_if(&mut self, depth: u32) -> &mut Self {
        self.idx(0x0D, depth)
    }

    pub fn block(&mut self) -> &mut Self {
        self.bytes.extend_from_slice(&[0x02, EMPTY]);
        self
    }

    pub fn loop_(&mut self) -> &mut Self {
        self.bytes.extend_from_slice(&[0x03, EMPTY]);
        self
    }

    pub fn if_(&mut self) -> &mut Self {
        self.bytes.extend_from_slice(&[0x04, EMPTY]);
        self
    }

    /// An `if` whose arms leave one i64.
    pub fn if_i64(&mut self) -> &mut Self {
        self.bytes.extend_from_slice(&[0x04, 0x7E]);
        self
    }

    pub fn else_(&mut self) -> &mut Self {
        self.op(0x05)
    }

    pub fn end(&mut self) -> &mut Self {
        self.op(0x0B)
    }

    pub fn unreachable(&mut self) -> &mut Self {
        self.op(0x00)
    }

    pub fn ret(&mut self) -> &mut Self {
        self.op(0x0F)
    }

    pub fn i32_const(&mut self, v: i32) -> &mut Self {
        self.bytes.push(0x41);
        sleb(&mut self.bytes, v as i64);
        self
    }

    pub fn i64_const(&mut self, v: i64) -> &mut Self {
        self.bytes.push(0x42);
        sleb(&mut self.bytes, v);
        self
    }

    pub fn f64_const(&mut self, v: f64) -> &mut Self {
        self.bytes.push(0x44);
        self.bytes.extend_from_slice(&v.to_bits().to_le_bytes());
        self
    }

    /// A load or store with its natural alignment and a constant offset.
    pub fn mem(&mut self, op: MemOp, offset: u32) -> &mut Self {
        let (code, align) = op.code();
        self.bytes.push(code);
        uleb(&mut self.bytes, align as u64);
        uleb(&mut self.bytes, offset as u64);
        self
    }

    pub fn memory_size(&mut self) -> &mut Self {
        self.bytes.extend_from_slice(&[0x3F, 0x00]);
        self
    }

    pub fn memory_copy(&mut self) -> &mut Self {
        self.bytes.extend_from_slice(&[0xFC, 0x0A, 0x00, 0x00]);
        self
    }

    pub fn memory_fill(&mut self) -> &mut Self {
        self.bytes.extend_from_slice(&[0xFC, 0x0B, 0x00]);
        self
    }

    /// The saturating truncations of the prefix 0xFC: f64 to i64, signed or unsigned.
    pub fn trunc_sat_f64(&mut self, signed: bool) -> &mut Self {
        self.bytes.extend_from_slice(&[0xFC, if signed { 0x06 } else { 0x07 }]);
        self
    }

    pub fn atomic(&mut self, a: Atomic, offset: u32) -> &mut Self {
        let code = match a {
            Atomic::Load => 0x11,
            Atomic::Store => 0x18,
            Atomic::Add => 0x1F,
            Atomic::Xchg => 0x42,
            Atomic::Cmpxchg => 0x49,
        };
        self.bytes.extend_from_slice(&[0xFE, code, 3]);
        uleb(&mut self.bytes, offset as u64);
        self
    }
}

/// Opcodes without immediates.
pub mod ops {
    pub const DROP: u8 = 0x1A;
    pub const SELECT: u8 = 0x1B;
    pub const I32_EQZ: u8 = 0x45;
    pub const I32_LT_U: u8 = 0x49;
    pub const I32_GT_U: u8 = 0x4B;
    pub const I64_EQZ: u8 = 0x50;
    pub const I64_EQ: u8 = 0x51;
    pub const I64_NE: u8 = 0x52;
    pub const I64_LT_S: u8 = 0x53;
    pub const I64_LT_U: u8 = 0x54;
    pub const I64_GT_S: u8 = 0x55;
    pub const I64_GT_U: u8 = 0x56;
    pub const I64_LE_S: u8 = 0x57;
    pub const I64_LE_U: u8 = 0x58;
    pub const I64_GE_S: u8 = 0x59;
    pub const I64_GE_U: u8 = 0x5A;
    pub const F32_EQ: u8 = 0x5B;
    pub const F32_NE: u8 = 0x5C;
    pub const F32_LT: u8 = 0x5D;
    pub const F32_GT: u8 = 0x5E;
    pub const F32_LE: u8 = 0x5F;
    pub const F32_GE: u8 = 0x60;
    pub const F64_EQ: u8 = 0x61;
    pub const F64_NE: u8 = 0x62;
    pub const F64_LT: u8 = 0x63;
    pub const F64_GT: u8 = 0x64;
    pub const F64_LE: u8 = 0x65;
    pub const F64_GE: u8 = 0x66;
    pub const I32_ADD: u8 = 0x6A;
    pub const I32_SUB: u8 = 0x6B;
    pub const I32_AND: u8 = 0x71;
    pub const I32_OR: u8 = 0x72;
    pub const I64_ADD: u8 = 0x7C;
    pub const I64_SUB: u8 = 0x7D;
    pub const I64_MUL: u8 = 0x7E;
    pub const I64_DIV_S: u8 = 0x7F;
    pub const I64_DIV_U: u8 = 0x80;
    pub const I64_REM_S: u8 = 0x81;
    pub const I64_REM_U: u8 = 0x82;
    pub const I64_AND: u8 = 0x83;
    pub const I64_OR: u8 = 0x84;
    pub const I64_XOR: u8 = 0x85;
    pub const I64_SHL: u8 = 0x86;
    pub const I64_SHR_S: u8 = 0x87;
    pub const I64_SHR_U: u8 = 0x88;
    pub const I64_ROTL: u8 = 0x89;
    pub const F32_SQRT: u8 = 0x91;
    pub const F32_ADD: u8 = 0x92;
    pub const F32_SUB: u8 = 0x93;
    pub const F32_MUL: u8 = 0x94;
    pub const F32_DIV: u8 = 0x95;
    pub const F64_SQRT: u8 = 0x9F;
    pub const F64_ADD: u8 = 0xA0;
    pub const F64_SUB: u8 = 0xA1;
    pub const F64_MUL: u8 = 0xA2;
    pub const F64_DIV: u8 = 0xA3;
    pub const I32_WRAP_I64: u8 = 0xA7;
    pub const I64_EXTEND_I32_U: u8 = 0xAD;
    pub const F32_CONVERT_I64_S: u8 = 0xB4;
    pub const F32_CONVERT_I64_U: u8 = 0xB5;
    pub const F32_DEMOTE_F64: u8 = 0xB6;
    pub const F64_CONVERT_I64_S: u8 = 0xB9;
    pub const F64_CONVERT_I64_U: u8 = 0xBA;
    pub const F64_PROMOTE_F32: u8 = 0xBB;
    pub const I32_REINTERPRET_F32: u8 = 0xBC;
    pub const I64_REINTERPRET_F64: u8 = 0xBD;
    pub const F32_REINTERPRET_I32: u8 = 0xBE;
    pub const F64_REINTERPRET_I64: u8 = 0xBF;
    pub const I64_EXTEND8_S: u8 = 0xC2;
    pub const I64_EXTEND16_S: u8 = 0xC3;
    pub const I64_EXTEND32_S: u8 = 0xC4;
}
