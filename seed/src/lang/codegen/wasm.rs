//! The wasm32 emitter (ADR 0158): records the lowering's operations per procedure, and after the data's layout writes each procedure as a WebAssembly function with the accumulator, the second register and the operand stack in locals, and frames and arguments on a stack in linear memory.

use std::cell::RefCell;
use std::rc::Rc;

use super::{Emitter, Fixup, Output, R, Sym};
use crate::lang::ast::{BinOp, Space, UnOp};
use crate::lang::sema::Checked;
use crate::lang::types::*;
use crate::wasm::code::{Atomic, MemOp, ops::*};
use crate::wasm::{Code, ExportKind, Func, Global, Module, ValType, data_segments};

/// The guard at address 0: no data lies below it, and in sandbox mode an access below it faults.
pub const GUARD: u64 = 65536;
/// The largest memory a module may grow to, in pages of 64 KiB: 1 GiB.
pub const MAX_PAGES: u32 = 16384;

/// The fault kinds `tamx.fault` receives.
pub const FAULT_INDEX: i64 = 1;
pub const FAULT_BOUNDS: i64 = 2;
pub const FAULT_STACK: i64 = 3;
pub const FAULT_ROUNDING: i64 = 4;

/// The imports, the helpers and the first procedure in the function index space.
const F_CALL: u32 = 0;
const F_WRITE: u32 = 1;
const F_FAULT: u32 = 2;
const F_COPY: u32 = 3;
const F_INDEX: u32 = 4;
const F_PROCS: u32 = 5;

/// The global that holds the stack pointer at a call.
const G_SP: u32 = 0;

/// The locals of a procedure's function: the accumulator, the second register, two scratch words, the frame base and the stack pointer, then the operand slots.
const L_ACC: u32 = 0;
const L_SEC: u32 = 1;
const L_T: u32 = 2;
const L_T2: u32 = 3;
const L_FB: u32 = 4;
const L_SP: u32 = 5;
const L_SLOTS: u32 = 6;

/// A load as x86 extends it: signed or unsigned per width, and the two big-endian views.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Load {
    I8,
    U8,
    I16,
    U16,
    U16Be,
    U32Be,
    I32,
    U32,
    W64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Store {
    B8,
    B16,
    B16Be,
    B32,
    B32Be,
    B64,
}

/// The narrowings of `normalize`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Norm {
    U8,
    U16,
    U32,
    I32,
    I8,
    I16,
}

/// A conversion of `as` from or to floating point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Conv {
    Same,
    Promote,
    Demote,
    /// An integer to a float, unsigned for u64.
    ToFloat { to: FloatKind, unsigned: bool },
    /// A float to an integer: truncated, saturated to the bounds, NaN as 0, then narrowed.
    ToInt { from: FloatKind, unsigned: bool, lo: i64, hi: i64, norm: Option<Norm> },
    Narrow(Option<Norm>),
}

/// One operation of the lowering, as the emitter recorded it.
#[derive(Clone, Debug)]
pub(super) enum Op {
    Bind(usize),
    Jump(usize),
    BranchZero(usize),
    BranchNonzero(usize),
    Imm(u64),
    AddrSym(Sym),
    AddrFrame(i64),
    LoadFrame(i64, Load),
    StoreFrame(i64),
    ZeroFrame(i64, u64, bool),
    Push,
    PopSecond,
    PopLeft,
    Load(Load),
    Store(Store),
    AddImm(i64),
    Scale(u64),
    AddSecond,
    Unary(UnOp),
    Normalize(Norm),
    Binary(BinOp, bool),
    FloatNeg(FloatKind),
    FloatBinary(BinOp, FloatKind),
    FloatConvert(Conv),
    FloatSqrt(FloatKind),
    Rounding,
    SetRounding,
    Call(usize),
    CallValue,
    DropArgs(usize),
    ForTest(i64, i64, bool, usize),
    ForStep(i64),
    ForRangeTest(i64, i64, bool, bool, usize),
    ForRangeStep(i64, i64, u64, bool, usize),
    CaseEq(u64, usize),
    CaseRange(u64, u64, usize),
    BranchTag(i64, bool, usize),
    IsTag(i64),
    LoadPayload,
    StorePayload,
    StoreTag(i64),
    CheckAddr(u64),
    CheckIndex(u64, u32, usize, bool),
    ArenaUsed(usize),
    ArenaNew(usize, usize, u64, i64),
    ZeroStatic(usize, u64),
    ZeroStaticWord(usize),
    AtomicLoad,
    AtomicCas,
    AtomicRmw(Atomic),
    Pause,
    CopySet(bool),
    Write,
    Service,
    Epilogue,
}

impl Op {
    /// The label a jump goes to.
    fn target(&self) -> Option<usize> {
        match self {
            Op::Jump(l) | Op::BranchZero(l) | Op::BranchNonzero(l) => Some(*l),
            Op::ForTest(.., l) | Op::ForRangeTest(.., l) | Op::ForRangeStep(.., l) => Some(*l),
            Op::CaseEq(_, l) | Op::CaseRange(_, _, l) | Op::BranchTag(_, _, l) => Some(*l),
            _ => None,
        }
    }
}

/// A procedure's operations and its frame size.
#[derive(Clone, Debug, Default)]
pub(super) struct ProcIr {
    pub frame: i64,
    pub ops: Vec<Op>,
    pub labels: usize,
}

/// What the emitter hands to the module writer: every procedure in order and the entry.
#[derive(Debug, Default)]
pub(super) struct WasmIr {
    pub procs: Vec<ProcIr>,
    pub kmain: Option<usize>,
    pub sandbox: bool,
}

pub(super) struct Wasm {
    shared: Rc<RefCell<WasmIr>>,
    procs: Vec<ProcIr>,
    cur: ProcIr,
    kmain: Option<usize>,
    listing: String,
    sandbox: bool,
    /// The static indices of `sys_services` and `sys_call`, which `sys.write` and `sys.call` name.
    services_slot: usize,
    call_slot: usize,
}

impl Wasm {
    pub(super) fn new(shared: Rc<RefCell<WasmIr>>, sandbox: bool, services_slot: usize, call_slot: usize) -> Wasm {
        Wasm { shared, procs: Vec::new(), cur: ProcIr::default(), kmain: None, listing: String::new(), sandbox, services_slot, call_slot }
    }

    fn rec(&mut self, op: Op) -> R<()> {
        self.listing.push_str(&format!("{:6}  {:?}\n", self.cur.ops.len(), op));
        self.cur.ops.push(op);
        Ok(())
    }
}

/// The load of a value of type `ty`, as x86's `load_mem` extends it.
fn load_kind(ty: &Type) -> R<Load> {
    Ok(match (ty.width(), ty.plain()) {
        (_, Type::Union(_)) => return Err("internal error: a union loaded as a value".to_string()),
        (1, Type::Int(IntKind::I8)) => Load::I8,
        (1, _) => Load::U8,
        (2, Type::Int(IntKind::I16)) => Load::I16,
        (2, Type::Int(IntKind::U16Be)) => Load::U16Be,
        (4, Type::Int(IntKind::U32Be)) => Load::U32Be,
        (2, _) => Load::U16,
        (4, Type::Int(IntKind::I32)) => Load::I32,
        (4, _) => Load::U32,
        _ => Load::W64,
    })
}

fn norm_kind(ty: &Type) -> Option<Norm> {
    match ty.plain() {
        Type::Int(IntKind::U8) => Some(Norm::U8),
        Type::Int(IntKind::U16) => Some(Norm::U16),
        Type::Int(IntKind::U32) => Some(Norm::U32),
        Type::Int(IntKind::I32) => Some(Norm::I32),
        Type::Int(IntKind::I8) => Some(Norm::I8),
        Type::Int(IntKind::I16) => Some(Norm::I16),
        _ => None,
    }
}

fn plain_memory(space: Space) -> R<()> {
    match space {
        Space::Port | Space::Mmio | Space::Phys | Space::Guest => Err(format!("internal error: a {}@ access on wasm32", space.name())),
        _ => Ok(()),
    }
}

impl Emitter for Wasm {
    /// The table index of the procedure about to start, which `Gen` keeps as its offset, so that a procedure value is its slot in the table.
    fn pos(&self) -> usize {
        self.procs.len() + 1
    }

    fn note(&mut self, line: &str) {
        self.listing.push_str(line);
    }

    fn new_label(&mut self) -> usize {
        self.cur.labels += 1;
        self.cur.labels - 1
    }

    fn bind(&mut self, label: usize) {
        self.listing.push_str(&format!("{:6}  Bind({})\n", self.cur.ops.len(), label));
        self.cur.ops.push(Op::Bind(label));
    }

    fn jump(&mut self, label: usize) -> R<()> {
        self.rec(Op::Jump(label))
    }

    fn branch_zero(&mut self, label: usize) -> R<()> {
        self.rec(Op::BranchZero(label))
    }

    fn branch_nonzero(&mut self, label: usize) -> R<()> {
        self.rec(Op::BranchNonzero(label))
    }

    fn resolve_labels(&mut self) -> R<()> {
        let p = std::mem::take(&mut self.cur);
        self.procs.push(p);
        Ok(())
    }

    fn take(&mut self) -> (Vec<u8>, String, Vec<Fixup>) {
        let mut ir = self.shared.borrow_mut();
        ir.procs = std::mem::take(&mut self.procs);
        ir.kmain = self.kmain;
        ir.sandbox = self.sandbox;
        (vec![0u8; GUARD as usize], std::mem::take(&mut self.listing), Vec::new())
    }

    fn asm_proc(&mut self, _body: &str, label: &str, _is_extern: &dyn Fn(&str) -> bool, _sym_of: &dyn Fn(&str) -> R<Sym>) -> R<()> {
        Err(format!("{}: asm procedures are not available on wasm32", label))
    }

    fn entry_boot(&mut self, _kmain: usize) -> R<()> {
        Err("a wasm32 module has no boot entry".to_string())
    }

    fn entry_host(&mut self, kmain: Option<usize>) -> R<()> {
        self.kmain = kmain;
        Ok(())
    }

    fn patch_entry(&self, _blob: &mut [u8], _bss_size: u64) -> R<()> {
        Err("a wasm32 module has no boot entry".to_string())
    }

    fn stub(&mut self, _idx: usize, _vector: u8) -> R<()> {
        Err("handlers are not available on wasm32".to_string())
    }

    fn prologue(&mut self, frame: i64) -> R<()> {
        self.cur = ProcIr { frame, ops: Vec::new(), labels: 0 };
        Ok(())
    }

    fn epilogue(&mut self) -> R<()> {
        self.rec(Op::Epilogue)
    }

    /// Arguments lie above the frame top, the last one at 0.
    fn param_disp(&self, i: usize, count: usize) -> i64 {
        8 * (count - 1 - i) as i64
    }

    fn imm(&mut self, v: u64) -> R<()> {
        self.rec(Op::Imm(v))
    }

    fn addr_sym(&mut self, sym: Sym) -> R<()> {
        self.rec(Op::AddrSym(sym))
    }

    fn addr_frame(&mut self, disp: i64) -> R<()> {
        self.rec(Op::AddrFrame(disp))
    }

    fn load_frame(&mut self, disp: i64, ty: &Type) -> R<()> {
        let k = load_kind(ty)?;
        self.rec(Op::LoadFrame(disp, k))
    }

    fn store_frame(&mut self, disp: i64) -> R<()> {
        self.rec(Op::StoreFrame(disp))
    }

    fn zero_frame(&mut self, disp: i64, size: u64, word: bool) -> R<()> {
        self.rec(Op::ZeroFrame(disp, size, word))
    }

    fn push(&mut self) -> R<()> {
        self.rec(Op::Push)
    }

    fn pop_second(&mut self) -> R<()> {
        self.rec(Op::PopSecond)
    }

    fn pop_left(&mut self) -> R<()> {
        self.rec(Op::PopLeft)
    }

    fn load(&mut self, space: Space, ty: &Type) -> R<()> {
        plain_memory(space)?;
        let k = load_kind(ty)?;
        self.rec(Op::Load(k))
    }

    fn store(&mut self, space: Space, ty: &Type) -> R<()> {
        plain_memory(space)?;
        if matches!(ty.plain(), Type::Union(_)) {
            return Err("internal error: a union stored as a value".to_string());
        }
        let k = match (ty.width(), ty.plain()) {
            (1, _) => Store::B8,
            (2, Type::Int(IntKind::U16Be)) => Store::B16Be,
            (2, _) => Store::B16,
            (4, Type::Int(IntKind::U32Be)) => Store::B32Be,
            (4, _) => Store::B32,
            _ => Store::B64,
        };
        self.rec(Op::Store(k))
    }

    fn add_imm(&mut self, v: i64) -> R<()> {
        self.rec(Op::AddImm(v))
    }

    fn scale(&mut self, size: u64) -> R<()> {
        self.rec(Op::Scale(size))
    }

    fn add_second(&mut self) -> R<()> {
        self.rec(Op::AddSecond)
    }

    fn unary(&mut self, op: UnOp) -> R<()> {
        self.rec(Op::Unary(op))
    }

    fn normalize(&mut self, ty: &Type) -> R<()> {
        match norm_kind(ty) {
            Some(n) => self.rec(Op::Normalize(n)),
            None => Ok(()),
        }
    }

    fn binary(&mut self, op: BinOp, signed: bool) -> R<()> {
        if matches!(op, BinOp::And | BinOp::Or) {
            return Err("internal error: a logical operator as a binary one".to_string());
        }
        self.rec(Op::Binary(op, signed))
    }

    fn float_neg(&mut self, f: FloatKind) -> R<()> {
        self.rec(Op::FloatNeg(f))
    }

    fn float_binary(&mut self, op: BinOp, f: FloatKind) -> R<()> {
        if !matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge) {
            return Err(format!("internal error: {:?} on floating point", op));
        }
        self.rec(Op::FloatBinary(op, f))
    }

    /// The conversions of x86's `float_convert`: integers round to nearest-even, floats truncate and saturate with NaN as 0.
    fn float_convert(&mut self, from: &Type, to: &Type) -> R<()> {
        let conv = match (from.float_kind(), to.float_kind()) {
            (Some(a), Some(b)) if a == b => Conv::Same,
            (Some(FloatKind::F32), Some(_)) => Conv::Promote,
            (Some(_), Some(_)) => Conv::Demote,
            (None, Some(b)) => Conv::ToFloat { to: b, unsigned: from.int_kind() == Some(IntKind::U64) },
            (Some(a), None) => {
                let k = to.int_kind().map(IntKind::view).unwrap_or(IntKind::U64);
                let (lo, hi) = match k {
                    IntKind::U8 => (0, 255),
                    IntKind::U16 => (0, 65535),
                    IntKind::U32 => (0, 0xFFFF_FFFF),
                    IntKind::I32 => (i32::MIN as i64, i32::MAX as i64),
                    IntKind::I8 => (i8::MIN as i64, i8::MAX as i64),
                    IntKind::I16 => (i16::MIN as i64, i16::MAX as i64),
                    _ => (i64::MIN, i64::MAX),
                };
                Conv::ToInt { from: a, unsigned: k == IntKind::U64, lo, hi, norm: norm_kind(to) }
            }
            (None, None) => Conv::Narrow(norm_kind(to)),
        };
        self.rec(Op::FloatConvert(conv))
    }

    fn float_sqrt(&mut self, f: FloatKind) -> R<()> {
        self.rec(Op::FloatSqrt(f))
    }

    /// WebAssembly rounds to nearest and keeps no flags: the checker refuses the flags, the mode reads as 0 and only 0 may be set.
    fn float_env(&mut self, name: &str) -> R<()> {
        match name {
            "rounding" => self.rec(Op::Rounding),
            "set_rounding" => self.rec(Op::SetRounding),
            other => Err(format!("float.{} is not available on wasm32", other)),
        }
    }

    fn call(&mut self, proc_idx: usize) -> R<()> {
        self.rec(Op::Call(proc_idx))
    }

    fn call_value(&mut self) -> R<()> {
        self.rec(Op::CallValue)
    }

    fn drop_args(&mut self, n: usize) -> R<()> {
        self.rec(Op::DropArgs(n))
    }

    fn for_test(&mut self, counter: i64, limit: i64, signed: bool, end: usize) -> R<()> {
        self.rec(Op::ForTest(counter, limit, signed, end))
    }

    fn for_step(&mut self, counter: i64) -> R<()> {
        self.rec(Op::ForStep(counter))
    }

    fn for_range_test(&mut self, low: i64, high: i64, signed: bool, inclusive: bool, end: usize) -> R<()> {
        self.rec(Op::ForRangeTest(low, high, signed, inclusive, end))
    }

    fn for_range_step(&mut self, counter: i64, bound: i64, step: u64, down: bool, end: usize) -> R<()> {
        self.rec(Op::ForRangeStep(counter, bound, step, down, end))
    }

    fn case_eq(&mut self, v: u64, label: usize) -> R<()> {
        self.rec(Op::CaseEq(v, label))
    }

    fn case_range(&mut self, lo: u64, width: u64, label: usize) -> R<()> {
        self.rec(Op::CaseRange(lo, width, label))
    }

    fn branch_tag(&mut self, tag: i64, equal: bool, label: usize) -> R<()> {
        self.rec(Op::BranchTag(tag, equal, label))
    }

    fn is_tag(&mut self, tag: i64) -> R<()> {
        self.rec(Op::IsTag(tag))
    }

    fn load_payload(&mut self) -> R<()> {
        self.rec(Op::LoadPayload)
    }

    fn store_payload(&mut self) -> R<()> {
        self.rec(Op::StorePayload)
    }

    fn store_tag(&mut self, tag: i64) -> R<()> {
        self.rec(Op::StoreTag(tag))
    }

    fn check_addr(&mut self, width: u64) -> R<()> {
        if self.sandbox { self.rec(Op::CheckAddr(width)) } else { Ok(()) }
    }

    fn check_index(&mut self, n: u64, line: u32, blob: usize, end_ok: bool) -> R<()> {
        self.rec(Op::CheckIndex(n, line, blob, end_ok))
    }

    fn arena_used(&mut self, counter: usize) -> R<()> {
        self.rec(Op::ArenaUsed(counter))
    }

    fn arena_new(&mut self, counter: usize, elems: usize, count: u64, size: i64) -> R<()> {
        self.rec(Op::ArenaNew(counter, elems, count, size))
    }

    fn zero_static(&mut self, slot: usize, size: u64) -> R<()> {
        self.rec(Op::ZeroStatic(slot, size))
    }

    fn zero_static_word(&mut self, slot: usize) -> R<()> {
        self.rec(Op::ZeroStaticWord(slot))
    }

    fn atomic_load(&mut self) -> R<()> {
        self.rec(Op::AtomicLoad)
    }

    fn atomic_cas(&mut self) -> R<()> {
        self.rec(Op::AtomicCas)
    }

    fn atomic_rmw(&mut self, name: &str) -> R<()> {
        let a = match name {
            "add" => Atomic::Add,
            "store" => Atomic::Store,
            "swap" => Atomic::Xchg,
            other => return Err(format!("internal error: atomic.{} not lowered", other)),
        };
        self.rec(Op::AtomicRmw(a))
    }

    fn cpu(&mut self, name: &str) -> R<()> {
        match name {
            "pause" => self.rec(Op::Pause),
            other => Err(format!("cpu.{} is not available on wasm32", other)),
        }
    }

    fn copy_set(&mut self, copy: bool) -> R<()> {
        self.rec(Op::CopySet(copy))
    }

    fn call_service(&mut self, slot: usize, args: usize) -> R<()> {
        match (slot, args) {
            (s, 2) if s == self.services_slot => self.rec(Op::Write),
            (s, 4) if s == self.call_slot => self.rec(Op::Service),
            _ => Err("internal error: a service slot wasm32 does not know".to_string()),
        }
    }
}

/// Where the data lies once `finish` has laid it out.
struct Layout<'a> {
    statics: &'a [u64],
    blobs: &'a [u64],
    stack_top: u64,
    stack_bottom: u64,
}

impl Layout<'_> {
    fn addr(&self, sym: Sym) -> R<i64> {
        Ok(match sym {
            Sym::Static(i) => self.statics[i] as i64,
            Sym::Blob(i) => self.blobs[i] as i64,
            Sym::Proc(i) => i as i64 + 1,
            Sym::StackTop => self.stack_top as i64,
            Sym::BssStart => return Err("internal error: bss_start in wasm32 code".to_string()),
            Sym::Stub(_) => return Err("handlers are not available on wasm32".to_string()),
        })
    }

    fn addr32(&self, sym: Sym) -> R<i32> {
        let a = self.addr(sym)?;
        if !(0..=u32::MAX as i64).contains(&a) {
            return Err("internal error: an address beyond 4 GiB".to_string());
        }
        Ok(a as u32 as i32)
    }
}

/// How a push travels: as an argument on the memory stack, or in an operand slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pushed {
    Memory,
    Slot,
}

/// Pairs every push with the operation that takes it: a call takes its arguments from memory, every other consumer from slots.
fn classify_pushes(ops: &[Op]) -> R<Vec<Option<Pushed>>> {
    let mut kinds = vec![None; ops.len()];
    let mut stack: Vec<usize> = Vec::new();
    let take = |stack: &mut Vec<usize>, kinds: &mut Vec<Option<Pushed>>, n: usize, k: Pushed| -> R<()> {
        for _ in 0..n {
            let at = stack.pop().ok_or("internal error: a pop without a push")?;
            kinds[at] = Some(k);
        }
        Ok(())
    };
    for (i, op) in ops.iter().enumerate() {
        match op {
            Op::Push => stack.push(i),
            Op::PopSecond | Op::PopLeft | Op::AtomicRmw(_) => take(&mut stack, &mut kinds, 1, Pushed::Slot)?,
            Op::AtomicCas | Op::CopySet(_) | Op::Write => take(&mut stack, &mut kinds, 2, Pushed::Slot)?,
            Op::Service => take(&mut stack, &mut kinds, 4, Pushed::Slot)?,
            Op::Call(_) | Op::CallValue => {
                let n = match ops.get(i + 1) {
                    Some(Op::DropArgs(n)) => *n,
                    _ => 0,
                };
                take(&mut stack, &mut kinds, n, Pushed::Memory)?;
            }
            _ => {}
        }
    }
    if !stack.is_empty() {
        return Err("internal error: a push nothing takes".to_string());
    }
    Ok(kinds)
}

/// A `block` or `loop` of a procedure's structure, over the operations from `start` up to `end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Region {
    start: usize,
    end: usize,
    is_loop: bool,
}

/// The blocks and loops of a procedure (ADR 0158): a label that jumps reach backwards opens a loop at its place that ends after the last such jump, a label reached forwards ends a block that starts before the first such jump; blocks start earlier and loops end later until all nest, and a jump into a loop from before it is refused. The result is the regions and, per label, its loop and its block.
fn structure(ops: &[Op], labels: usize) -> R<(Vec<Region>, Vec<Option<usize>>, Vec<Option<usize>>)> {
    let mut pos = vec![None; labels];
    for (i, op) in ops.iter().enumerate() {
        if let Op::Bind(l) = op {
            if pos[*l].is_some() {
                return Err("internal error: a label bound twice".to_string());
            }
            pos[*l] = Some(i);
        }
    }
    let mut first_fwd: Vec<Option<usize>> = vec![None; labels];
    let mut last_back: Vec<Option<usize>> = vec![None; labels];
    for (i, op) in ops.iter().enumerate() {
        if let Some(l) = op.target() {
            let p = pos[l].ok_or("internal error: a jump to an unbound label")?;
            if p > i {
                first_fwd[l] = Some(first_fwd[l].map_or(i, |f| f.min(i)));
            } else {
                last_back[l] = Some(last_back[l].map_or(i, |b| b.max(i)));
            }
        }
    }
    let mut regions = Vec::new();
    let mut loop_of = vec![None; labels];
    let mut block_of = vec![None; labels];
    for l in 0..labels {
        if let (Some(p), Some(b)) = (pos[l], last_back[l]) {
            loop_of[l] = Some(regions.len());
            regions.push(Region { start: p, end: b + 1, is_loop: true });
        }
        if let (Some(p), Some(f)) = (pos[l], first_fwd[l]) {
            block_of[l] = Some(regions.len());
            regions.push(Region { start: f, end: p, is_loop: false });
        }
    }
    loop {
        let mut changed = false;
        for i in 0..regions.len() {
            for j in 0..regions.len() {
                let (a, b) = (regions[i], regions[j]);
                // b starts inside a and ends after it.
                if a.start < b.start && b.start < a.end && a.end < b.end {
                    if !b.is_loop {
                        regions[j].start = a.start;
                    } else if a.is_loop {
                        regions[i].end = b.end;
                    } else {
                        // A block that starts before a loop and ends inside it: a jump into the loop.
                        return Err("internal error: a jump into a loop, which wasm32 cannot structure".to_string());
                    }
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    Ok((regions, loop_of, block_of))
}

/// Writes the module of a lowered program: the procedures of `ir`, the data of `out` from address 0 on, the stack below `stack_top`, and the imports, exports, table and globals of the interface (docs/kernel/wasm-design.md).
pub(super) fn encode(c: &Checked, ir: &WasmIr, out: &Output, stack_size: u64) -> R<Vec<u8>> {
    let stack_top = out.blob.len() as u64 + out.bss_size;
    if stack_top >= MAX_PAGES as u64 * 65536 {
        return Err(format!("the program needs {} bytes, more than a wasm32 module may hold", stack_top));
    }
    let layout = Layout { statics: &out.static_offsets, blobs: &out.blob_offsets, stack_top, stack_bottom: stack_top - stack_size };
    let mut m = Module::default();
    let t_proc = m.type_index(&[], &[ValType::I64]);
    let t_call = m.type_index(&[ValType::I64; 4], &[ValType::I64]);
    let t_two = m.type_index(&[ValType::I64; 2], &[]);
    let t_entry = m.type_index(&[ValType::I64], &[ValType::I64]);
    let t_three = m.type_index(&[ValType::I64; 3], &[]);
    let t_four = m.type_index(&[ValType::I64; 4], &[]);
    m.imports.push(("tamx".to_string(), "call".to_string(), t_call));
    m.imports.push(("tamx".to_string(), "write".to_string(), t_two));
    m.imports.push(("tamx".to_string(), "fault".to_string(), t_two));
    m.funcs.push(copy_helper(t_three));
    m.funcs.push(index_helper(t_four));
    for (i, p) in ir.procs.iter().enumerate() {
        let body = proc_body(p, &layout, ir.sandbox, t_proc).map_err(|e| format!("{} (procedure {})", e, c.procs[i].name))?;
        m.funcs.push(body);
    }
    let kmain = F_PROCS + ir.procs.len() as u32;
    m.funcs.push(entry_func(ir.kmain, stack_top, t_entry));
    m.table = Some(ir.procs.len() as u32 + 1);
    m.elements.push((1, (0..ir.procs.len() as u32).map(|i| F_PROCS + i).collect()));
    let pages = stack_top.div_ceil(65536) as u32;
    m.memory = Some((pages, MAX_PAGES, false));
    m.globals.push(Global { ty: ValType::I32, mutable: true, init: stack_top as i64 });
    m.globals.push(Global { ty: ValType::I32, mutable: false, init: stack_top as i64 });
    m.exports.push(("memory".to_string(), ExportKind::Memory(0)));
    m.exports.push(("kmain".to_string(), ExportKind::Func(kmain)));
    m.exports.push(("heap_base".to_string(), ExportKind::Global(1)));
    m.data = data_segments(&out.blob, 0, 64);
    let mut names = vec![(F_CALL, "tamx.call".to_string()), (F_WRITE, "tamx.write".to_string()), (F_FAULT, "tamx.fault".to_string())];
    names.push((F_COPY, "mem.copy".to_string()));
    names.push((F_INDEX, "index_fault".to_string()));
    for (i, p) in c.procs.iter().enumerate() {
        names.push((F_PROCS + i as u32, p.name.clone()));
    }
    names.push((kmain, "kmain.entry".to_string()));
    m.names = names;
    Ok(m.encode())
}

/// The exported entry `kmain(u) -> u64`: the argument below the stack's top, the stack pointer there, then the program's kmain, or 0 without one.
fn entry_func(kmain: Option<usize>, stack_top: u64, ty: u32) -> Func {
    let mut c = Code::default();
    match kmain {
        Some(k) => {
            let arg = (stack_top - 8) as u32 as i32;
            c.i32_const(arg).local_get(0).mem(MemOp::I64Store, 0);
            c.i32_const(arg).global_set(G_SP);
            c.call(F_PROCS + k as u32);
            c.i32_const(stack_top as u32 as i32).global_set(G_SP);
        }
        None => {
            c.i64_const(0);
        }
    }
    Func { ty, locals: vec![], body: c.bytes }
}

/// `mem.copy(dst, src, n)`: forward byte by byte when dst lies inside the source above its start, as x86's `rep movsb` copies, else `memory.copy`; nothing for 0 bytes.
fn copy_helper(ty: u32) -> Func {
    let (dst, src, n, i) = (0, 1, 2, 3);
    let mut c = Code::default();
    c.local_get(n).op(I64_EQZ).if_().ret().end();
    c.local_get(dst).local_get(src).op(I64_SUB).local_tee(i).op(I64_EQZ).op(I32_EQZ);
    c.local_get(i).local_get(n).op(I64_LT_U).op(I32_AND);
    c.if_();
    c.i64_const(0).local_set(i);
    c.loop_();
    c.local_get(dst).local_get(i).op(I64_ADD).op(I32_WRAP_I64);
    c.local_get(src).local_get(i).op(I64_ADD).op(I32_WRAP_I64).mem(MemOp::I64Load8U, 0);
    c.mem(MemOp::I64Store8, 0);
    c.local_get(i).i64_const(1).op(I64_ADD).local_tee(i).local_get(n).op(I64_LT_U).br_if(0);
    c.end();
    c.else_();
    c.local_get(dst).op(I32_WRAP_I64).local_get(src).op(I32_WRAP_I64).local_get(n).op(I32_WRAP_I64).memory_copy();
    c.end();
    Func { ty, locals: vec![(1, ValType::I64)], body: c.bytes }
}

/// A failed index check: the file's name, the line, the length and the index as four words below the stack pointer, whose address `tamx.fault` gets.
fn index_helper(ty: u32) -> Func {
    let at = 4;
    let mut c = Code::default();
    c.global_get(G_SP).i32_const(32).op(I32_SUB).local_tee(at);
    c.local_get(0).mem(MemOp::I64Store, 0);
    for k in 1..4u32 {
        c.local_get(at).local_get(k).mem(MemOp::I64Store, 8 * k);
    }
    c.i64_const(FAULT_INDEX).local_get(at).op(I64_EXTEND_I32_U).call(F_FAULT).unreachable();
    Func { ty, locals: vec![(1, ValType::I32)], body: c.bytes }
}

/// The state of a function body being written.
struct Body<'a> {
    c: Code,
    frame: i64,
    layout: &'a Layout<'a>,
    sandbox: bool,
    /// The open regions, innermost last.
    open: Vec<usize>,
    /// Operand slots in use.
    slots: u32,
    max_slots: u32,
}

impl Body<'_> {
    /// The offset from the frame base of a frame displacement.
    fn off(&self, disp: i64) -> R<u32> {
        let o = self.frame + disp;
        if !(0..=u32::MAX as i64).contains(&o) {
            return Err(format!("internal error: frame offset {} out of range", o));
        }
        Ok(o as u32)
    }

    fn set_acc(&mut self) {
        self.c.local_set(L_ACC);
    }

    /// The accumulator as an address.
    fn acc32(&mut self) {
        self.c.local_get(L_ACC).op(I32_WRAP_I64);
    }

    fn push_slot(&mut self) -> u32 {
        let s = L_SLOTS + self.slots;
        self.slots += 1;
        self.max_slots = self.max_slots.max(self.slots);
        s
    }

    fn pop_slot(&mut self) -> R<u32> {
        if self.slots == 0 {
            return Err("internal error: an operand slot popped while none is held".to_string());
        }
        self.slots -= 1;
        Ok(L_SLOTS + self.slots)
    }

    /// Faults with `kind` and the word in local `at` when the condition on the stack holds.
    fn fault_if(&mut self, kind: i64, at: u32) {
        self.c.if_().i64_const(kind).local_get(at).call(F_FAULT).unreachable().end();
    }

    /// Sandbox: the access of `width` bytes at the address in local `at` lies between the guard and the memory's end.
    fn check_range_const(&mut self, at: u32, width: u64) {
        self.c.local_get(at).i64_const(GUARD as i64).op(I64_LT_U);
        self.c.local_get(at).memory_size().op(I64_EXTEND_I32_U).i64_const(16).op(I64_SHL).i64_const(width as i64).op(I64_SUB).op(I64_GT_U);
        self.c.op(I32_OR);
        self.fault_if(FAULT_BOUNDS, at);
    }

    /// Sandbox: `[at, at + n)` lies between the guard and the memory's end, with n in local `n`.
    fn check_range_var(&mut self, at: u32, n: u32) {
        self.c.local_get(at).i64_const(GUARD as i64).op(I64_LT_U);
        self.c.memory_size().op(I64_EXTEND_I32_U).i64_const(16).op(I64_SHL).local_tee(L_T2).local_get(n).op(I64_LT_U).op(I32_OR);
        self.c.local_get(at).local_get(L_T2).local_get(n).op(I64_SUB).op(I64_GT_U).op(I32_OR);
        self.fault_if(FAULT_BOUNDS, at);
    }

    /// The value of a load of kind `k` from the address on the stack, with `offset`.
    fn load(&mut self, k: Load, offset: u32) {
        match k {
            Load::I8 => self.c.mem(MemOp::I64Load8S, offset),
            Load::U8 => self.c.mem(MemOp::I64Load8U, offset),
            Load::I16 => self.c.mem(MemOp::I64Load16S, offset),
            Load::U16 => self.c.mem(MemOp::I64Load16U, offset),
            Load::I32 => self.c.mem(MemOp::I64Load32S, offset),
            Load::U32 => self.c.mem(MemOp::I64Load32U, offset),
            Load::W64 => self.c.mem(MemOp::I64Load, offset),
            Load::U16Be => {
                self.c.mem(MemOp::I64Load16U, offset);
                self.swap16();
                &mut self.c
            }
            Load::U32Be => {
                self.c.mem(MemOp::I64Load32U, offset);
                self.swap32();
                &mut self.c
            }
        };
    }

    /// Swaps the two low bytes of the value on the stack, which has no other bits.
    fn swap16(&mut self) {
        self.c.local_tee(L_T).i64_const(8).op(I64_SHR_U);
        self.c.local_get(L_T).i64_const(0xFF).op(I64_AND).i64_const(8).op(I64_SHL).op(I64_OR);
    }

    /// Reverses the four low bytes of the value on the stack and clears the rest, as `bswap eax`.
    fn swap32(&mut self) {
        self.c.local_tee(L_T).i64_const(24).op(I64_SHR_U).i64_const(0xFF).op(I64_AND);
        self.c.local_get(L_T).i64_const(8).op(I64_SHR_U).i64_const(0xFF00).op(I64_AND).op(I64_OR);
        self.c.local_get(L_T).i64_const(8).op(I64_SHL).i64_const(0xFF_0000).op(I64_AND).op(I64_OR);
        self.c.local_get(L_T).i64_const(24).op(I64_SHL).i64_const(0xFF00_0000).op(I64_AND).op(I64_OR);
    }

    fn normalize(&mut self, n: Norm) {
        self.c.local_get(L_ACC);
        match n {
            Norm::U8 => self.c.i64_const(0xFF).op(I64_AND),
            Norm::U16 => self.c.i64_const(0xFFFF).op(I64_AND),
            Norm::U32 => self.c.i64_const(0xFFFF_FFFF).op(I64_AND),
            Norm::I32 => self.c.op(I64_EXTEND32_S),
            Norm::I8 => self.c.op(I64_EXTEND8_S),
            Norm::I16 => self.c.op(I64_EXTEND16_S),
        };
        self.set_acc();
    }

    /// The accumulator as a float of kind f on the stack.
    fn acc_float(&mut self, f: FloatKind, local: u32) {
        self.c.local_get(local);
        match f {
            FloatKind::F64 => self.c.op(F64_REINTERPRET_I64),
            FloatKind::F32 => self.c.op(I32_WRAP_I64).op(F32_REINTERPRET_I32),
        };
    }

    /// The float of kind f on the stack back into the accumulator; an f32 with its upper half clear.
    fn float_acc(&mut self, f: FloatKind) {
        match f {
            FloatKind::F64 => self.c.op(I64_REINTERPRET_F64),
            FloatKind::F32 => self.c.op(I32_REINTERPRET_F32).op(I64_EXTEND_I32_U),
        };
        self.set_acc();
    }

    /// The branch depth of a region from the current position.
    fn depth(&self, region: usize) -> R<u32> {
        match self.open.iter().rposition(|r| *r == region) {
            Some(k) => Ok((self.open.len() - 1 - k) as u32),
            None => Err("internal error: a jump to a region that is not open".to_string()),
        }
    }
}

/// The function of one procedure.
fn proc_body(p: &ProcIr, layout: &Layout, sandbox: bool, ty: u32) -> R<Func> {
    let kinds = classify_pushes(&p.ops)?;
    let (regions, loop_of, block_of) = structure(&p.ops, p.labels)?;
    let mut opens: Vec<Vec<usize>> = vec![Vec::new(); p.ops.len() + 1];
    for (i, r) in regions.iter().enumerate() {
        opens[r.start].push(i);
    }
    for o in opens.iter_mut() {
        // The region that ends last opens first; a loop opens inside a block of the same end.
        o.sort_by_key(|&i| (std::cmp::Reverse(regions[i].end), regions[i].is_loop));
    }
    let mut b = Body { c: Code::default(), frame: p.frame, layout, sandbox, open: Vec::new(), slots: 0, max_slots: 0 };
    // The deepest the arguments go below the frame, which the prologue's check reserves with room for a fault's record.
    let mut args = 0u64;
    let mut max_args = 0u64;
    for (i, op) in p.ops.iter().enumerate() {
        match op {
            Op::Push if kinds[i] == Some(Pushed::Memory) => {
                args += 8;
                max_args = max_args.max(args);
            }
            Op::DropArgs(n) => args = args.saturating_sub(8 * *n as u64),
            _ => {}
        }
    }
    let need = layout.stack_bottom + p.frame as u64 + max_args + 32;
    if need > u32::MAX as u64 {
        return Err("a frame too large for wasm32".to_string());
    }
    // Prologue: the frame below the caller's stack pointer, unless it would reach below the stack.
    b.c.global_get(G_SP).i32_const(need as u32 as i32).op(I32_LT_U);
    b.c.if_().i64_const(FAULT_STACK).global_get(G_SP).op(I64_EXTEND_I32_U).call(F_FAULT).unreachable().end();
    b.c.global_get(G_SP).i32_const(p.frame as i32).op(I32_SUB).local_tee(L_FB).local_set(L_SP);
    // The operand slots and the memory stack's depth at every label, which every jump to it must find alike.
    let mut at_label: Vec<Option<u32>> = vec![None; p.labels];
    let mut jumps: Vec<(usize, u32)> = Vec::new();
    for (i, op) in p.ops.iter().enumerate() {
        while let Some(&top) = b.open.last() {
            if regions[top].end == i {
                b.c.end();
                b.open.pop();
            } else {
                break;
            }
        }
        for &r in &opens[i] {
            if let Some(&top) = b.open.last()
                && regions[r].end > regions[top].end
            {
                return Err("internal error: regions that do not nest".to_string());
            }
            if regions[r].is_loop {
                b.c.loop_();
            } else {
                b.c.block();
            }
            b.open.push(r);
        }
        if let Some(l) = op.target() {
            jumps.push((l, b.slots));
        }
        emit(&mut b, op, i, &kinds, &loop_of, &block_of, &mut at_label)?;
    }
    while b.open.pop().is_some() {
        b.c.end();
    }
    for (l, slots) in jumps {
        if at_label[l] != Some(slots) {
            return Err("internal error: a jump that holds other operands than its label".to_string());
        }
    }
    b.c.local_get(L_ACC);
    let locals = vec![(4, ValType::I64), (2, ValType::I32), (b.max_slots, ValType::I64)];
    Ok(Func { ty, locals, body: b.c.bytes })
}

/// The branch to a label from the operation at `i`: the loop's start backwards, the block's end forwards.
fn branch_depth(b: &Body, label: usize, loop_of: &[Option<usize>], block_of: &[Option<usize>], at_label: &[Option<u32>]) -> R<u32> {
    let backward = at_label[label].is_some();
    let region = if backward { loop_of[label] } else { block_of[label] };
    b.depth(region.ok_or("internal error: a jump without its region")?)
}

fn emit(b: &mut Body, op: &Op, i: usize, kinds: &[Option<Pushed>], loop_of: &[Option<usize>], block_of: &[Option<usize>], at_label: &mut [Option<u32>]) -> R<()> {
    let depth = |b: &Body, l: usize, at_label: &[Option<u32>]| branch_depth(b, l, loop_of, block_of, at_label);
    match op {
        Op::Bind(l) => at_label[*l] = Some(b.slots),
        Op::Jump(l) => {
            let d = depth(b, *l, at_label)?;
            b.c.br(d);
        }
        Op::BranchZero(l) => {
            let d = depth(b, *l, at_label)?;
            b.c.local_get(L_ACC).op(I32_WRAP_I64).op(I32_EQZ).br_if(d);
        }
        Op::BranchNonzero(l) => {
            let d = depth(b, *l, at_label)?;
            b.c.local_get(L_ACC).op(I32_WRAP_I64).br_if(d);
        }
        Op::Imm(v) => {
            b.c.i64_const(*v as i64);
            b.set_acc();
        }
        Op::AddrSym(s) => {
            let a = b.layout.addr(*s)?;
            b.c.i64_const(a);
            b.set_acc();
        }
        Op::AddrFrame(d) => {
            let o = b.off(*d)?;
            b.c.local_get(L_FB).i32_const(o as i32).op(I32_ADD).op(I64_EXTEND_I32_U);
            b.set_acc();
        }
        Op::LoadFrame(d, k) => {
            let o = b.off(*d)?;
            b.c.local_get(L_FB);
            b.load(*k, o);
            b.set_acc();
        }
        Op::StoreFrame(d) => {
            let o = b.off(*d)?;
            b.c.local_get(L_FB).local_get(L_ACC).mem(MemOp::I64Store, o);
        }
        Op::ZeroFrame(d, size, word) => {
            let o = b.off(*d)?;
            if *word {
                b.c.local_get(L_FB).i64_const(0).mem(MemOp::I64Store, o);
            } else {
                b.c.local_get(L_FB).i32_const(o as i32).op(I32_ADD).i32_const(0).i32_const(*size as u32 as i32).memory_fill();
            }
        }
        Op::Push => match kinds[i] {
            Some(Pushed::Memory) => {
                b.c.local_get(L_SP).i32_const(8).op(I32_SUB).local_tee(L_SP).local_get(L_ACC).mem(MemOp::I64Store, 0);
            }
            _ => {
                let s = b.push_slot();
                b.c.local_get(L_ACC).local_set(s);
            }
        },
        Op::PopSecond => {
            let s = b.pop_slot()?;
            b.c.local_get(s).local_set(L_SEC);
        }
        Op::PopLeft => {
            let s = b.pop_slot()?;
            b.c.local_get(L_ACC).local_set(L_SEC).local_get(s).local_set(L_ACC);
        }
        Op::Load(k) => {
            b.acc32();
            b.load(*k, 0);
            b.set_acc();
        }
        Op::Store(k) => {
            b.c.local_get(L_SEC).op(I32_WRAP_I64).local_get(L_ACC);
            match k {
                Store::B8 => b.c.mem(MemOp::I64Store8, 0),
                Store::B16 => b.c.mem(MemOp::I64Store16, 0),
                Store::B32 => b.c.mem(MemOp::I64Store32, 0),
                Store::B64 => b.c.mem(MemOp::I64Store, 0),
                Store::B16Be => {
                    b.c.i64_const(0xFFFF).op(I64_AND);
                    b.swap16();
                    b.c.mem(MemOp::I64Store16, 0)
                }
                Store::B32Be => {
                    b.swap32();
                    b.c.mem(MemOp::I64Store32, 0)
                }
            };
        }
        Op::AddImm(v) => {
            b.c.local_get(L_ACC).i64_const(*v).op(I64_ADD);
            b.set_acc();
        }
        Op::Scale(size) => {
            b.c.local_get(L_ACC).i64_const(*size as i64).op(I64_MUL);
            b.set_acc();
        }
        Op::AddSecond => {
            b.c.local_get(L_ACC).local_get(L_SEC).op(I64_ADD);
            b.set_acc();
        }
        Op::Unary(u) => {
            match u {
                UnOp::Neg => b.c.i64_const(0).local_get(L_ACC).op(I64_SUB),
                UnOp::BitNot => b.c.local_get(L_ACC).i64_const(-1).op(I64_XOR),
                UnOp::Not => b.c.local_get(L_ACC).i64_const(1).op(I64_XOR),
            };
            b.set_acc();
        }
        Op::Normalize(n) => b.normalize(*n),
        Op::Binary(op, signed) => {
            b.c.local_get(L_ACC).local_get(L_SEC);
            let (code, compare) = match (op, signed) {
                (BinOp::Add, _) => (I64_ADD, false),
                (BinOp::Sub, _) => (I64_SUB, false),
                (BinOp::Mul, _) => (I64_MUL, false),
                (BinOp::Div, true) => (I64_DIV_S, false),
                (BinOp::Div, false) => (I64_DIV_U, false),
                (BinOp::Rem, true) => (I64_REM_S, false),
                (BinOp::Rem, false) => (I64_REM_U, false),
                (BinOp::Shl, _) => (I64_SHL, false),
                (BinOp::Shr, true) => (I64_SHR_S, false),
                (BinOp::Shr, false) => (I64_SHR_U, false),
                (BinOp::BitAnd, _) => (I64_AND, false),
                (BinOp::BitOr, _) => (I64_OR, false),
                (BinOp::BitXor, _) => (I64_XOR, false),
                (BinOp::Eq, _) => (I64_EQ, true),
                (BinOp::Ne, _) => (I64_NE, true),
                (BinOp::Lt, true) => (I64_LT_S, true),
                (BinOp::Lt, false) => (I64_LT_U, true),
                (BinOp::Le, true) => (I64_LE_S, true),
                (BinOp::Le, false) => (I64_LE_U, true),
                (BinOp::Gt, true) => (I64_GT_S, true),
                (BinOp::Gt, false) => (I64_GT_U, true),
                (BinOp::Ge, true) => (I64_GE_S, true),
                (BinOp::Ge, false) => (I64_GE_U, true),
                (BinOp::And | BinOp::Or, _) => return Err("internal error: a logical operator as a binary one".to_string()),
            };
            b.c.op(code);
            if compare {
                b.c.op(I64_EXTEND_I32_U);
            }
            b.set_acc();
        }
        Op::FloatNeg(f) => {
            match f {
                FloatKind::F64 => b.c.local_get(L_ACC).i64_const(i64::MIN).op(I64_XOR),
                FloatKind::F32 => b.c.local_get(L_ACC).i64_const(0x8000_0000).op(I64_XOR).i64_const(0xFFFF_FFFF).op(I64_AND),
            };
            b.set_acc();
        }
        Op::FloatBinary(op, f) => {
            b.acc_float(*f, L_ACC);
            b.acc_float(*f, L_SEC);
            let d = *f == FloatKind::F64;
            let pick = |a: u8, s: u8| if d { a } else { s };
            let (code, compare) = match op {
                BinOp::Add => (pick(F64_ADD, F32_ADD), false),
                BinOp::Sub => (pick(F64_SUB, F32_SUB), false),
                BinOp::Mul => (pick(F64_MUL, F32_MUL), false),
                BinOp::Div => (pick(F64_DIV, F32_DIV), false),
                BinOp::Eq => (pick(F64_EQ, F32_EQ), true),
                BinOp::Ne => (pick(F64_NE, F32_NE), true),
                BinOp::Lt => (pick(F64_LT, F32_LT), true),
                BinOp::Le => (pick(F64_LE, F32_LE), true),
                BinOp::Gt => (pick(F64_GT, F32_GT), true),
                BinOp::Ge => (pick(F64_GE, F32_GE), true),
                other => return Err(format!("internal error: {:?} on floating point", other)),
            };
            b.c.op(code);
            if compare {
                b.c.op(I64_EXTEND_I32_U);
                b.set_acc();
            } else {
                b.float_acc(*f);
            }
        }
        Op::FloatConvert(conv) => match *conv {
            Conv::Same => {}
            Conv::Promote => {
                b.acc_float(FloatKind::F32, L_ACC);
                b.c.op(F64_PROMOTE_F32);
                b.float_acc(FloatKind::F64);
            }
            Conv::Demote => {
                b.acc_float(FloatKind::F64, L_ACC);
                b.c.op(F32_DEMOTE_F64);
                b.float_acc(FloatKind::F32);
            }
            Conv::ToFloat { to, unsigned } => {
                b.c.local_get(L_ACC);
                b.c.op(match (to, unsigned) {
                    (FloatKind::F64, false) => F64_CONVERT_I64_S,
                    (FloatKind::F64, true) => F64_CONVERT_I64_U,
                    (FloatKind::F32, false) => F32_CONVERT_I64_S,
                    (FloatKind::F32, true) => F32_CONVERT_I64_U,
                });
                b.float_acc(to);
            }
            Conv::ToInt { from, unsigned, lo, hi, norm } => {
                b.acc_float(from, L_ACC);
                if from == FloatKind::F32 {
                    b.c.op(F64_PROMOTE_F32);
                }
                b.c.trunc_sat_f64(!unsigned);
                if !unsigned && (lo, hi) != (i64::MIN, i64::MAX) {
                    b.c.local_set(L_T);
                    b.c.i64_const(lo).local_get(L_T).local_get(L_T).i64_const(lo).op(I64_LT_S).op(SELECT).local_set(L_T);
                    b.c.i64_const(hi).local_get(L_T).local_get(L_T).i64_const(hi).op(I64_GT_S).op(SELECT);
                }
                b.set_acc();
                if let Some(n) = norm {
                    b.normalize(n);
                }
            }
            Conv::Narrow(norm) => {
                if let Some(n) = norm {
                    b.normalize(n);
                }
            }
        },
        Op::FloatSqrt(f) => {
            b.acc_float(*f, L_ACC);
            b.c.op(if *f == FloatKind::F64 { F64_SQRT } else { F32_SQRT });
            b.float_acc(*f);
        }
        Op::Rounding => {
            b.c.i64_const(0);
            b.set_acc();
        }
        Op::SetRounding => {
            b.c.local_get(L_ACC).i64_const(3).op(I64_AND).op(I64_EQZ).op(I32_EQZ);
            b.fault_if(FAULT_ROUNDING, L_ACC);
        }
        Op::Call(k) => {
            b.c.local_get(L_SP).global_set(G_SP).call(F_PROCS + *k as u32);
            b.set_acc();
        }
        Op::CallValue => {
            b.c.local_get(L_SP).global_set(G_SP).local_get(L_ACC).op(I32_WRAP_I64).call_indirect(0);
            b.set_acc();
        }
        Op::DropArgs(n) => {
            b.c.local_get(L_SP).i32_const(8 * *n as i32).op(I32_ADD).local_set(L_SP);
        }
        Op::ForTest(counter, limit, signed, l) => {
            let (oc, ol) = (b.off(*counter)?, b.off(*limit)?);
            let d = depth(b, *l, at_label)?;
            b.c.local_get(L_FB).mem(MemOp::I64Load, oc).local_tee(L_ACC).local_get(L_FB).mem(MemOp::I64Load, ol);
            b.c.op(if *signed { I64_GE_S } else { I64_GE_U }).br_if(d);
        }
        Op::ForStep(counter) => {
            let o = b.off(*counter)?;
            b.c.local_get(L_FB).local_get(L_FB).mem(MemOp::I64Load, o).i64_const(1).op(I64_ADD).mem(MemOp::I64Store, o);
        }
        Op::ForRangeTest(low, high, signed, inclusive, l) => {
            let (olo, ohi) = (b.off(*low)?, b.off(*high)?);
            let d = depth(b, *l, at_label)?;
            b.c.local_get(L_FB).mem(MemOp::I64Load, olo).local_tee(L_ACC).local_get(L_FB).mem(MemOp::I64Load, ohi);
            b.c.op(match (signed, inclusive) {
                (true, false) => I64_GE_S,
                (true, true) => I64_GT_S,
                (false, false) => I64_GE_U,
                (false, true) => I64_GT_U,
            });
            b.c.br_if(d);
            if !inclusive {
                b.c.local_get(L_FB).local_get(L_FB).mem(MemOp::I64Load, ohi).i64_const(1).op(I64_SUB).mem(MemOp::I64Store, ohi);
            }
        }
        Op::ForRangeStep(counter, bound, step, down, l) => {
            let (oc, ob) = (b.off(*counter)?, b.off(*bound)?);
            let d = depth(b, *l, at_label)?;
            let (from, minus) = if *down { (oc, ob) } else { (ob, oc) };
            b.c.local_get(L_FB).mem(MemOp::I64Load, from).local_get(L_FB).mem(MemOp::I64Load, minus).op(I64_SUB);
            b.c.local_tee(L_ACC).i64_const(*step as i64).op(I64_LT_U).br_if(d);
            b.c.local_get(L_FB).local_get(L_FB).mem(MemOp::I64Load, oc).i64_const(*step as i64).op(if *down { I64_SUB } else { I64_ADD }).mem(MemOp::I64Store, oc);
        }
        Op::CaseEq(v, l) => {
            let d = depth(b, *l, at_label)?;
            b.c.local_get(L_ACC).i64_const(*v as i64).op(I64_EQ).br_if(d);
        }
        Op::CaseRange(lo, width, l) => {
            let d = depth(b, *l, at_label)?;
            b.c.local_get(L_ACC).i64_const(*lo as i64).op(I64_SUB).i64_const(*width as i64).op(I64_LT_U).br_if(d);
        }
        Op::BranchTag(tag, equal, l) => {
            let d = depth(b, *l, at_label)?;
            b.acc32();
            b.c.mem(MemOp::I64Load, 0).i64_const(*tag).op(if *equal { I64_EQ } else { I64_NE }).br_if(d);
        }
        Op::IsTag(tag) => {
            b.acc32();
            b.c.mem(MemOp::I64Load, 0).i64_const(*tag).op(I64_EQ).op(I64_EXTEND_I32_U);
            b.set_acc();
        }
        Op::LoadPayload => {
            b.acc32();
            b.c.mem(MemOp::I64Load, 8);
            b.set_acc();
        }
        Op::StorePayload => {
            b.c.local_get(L_SEC).op(I32_WRAP_I64).local_get(L_ACC).mem(MemOp::I64Store, 8);
        }
        Op::StoreTag(tag) => {
            b.c.local_get(L_SEC).op(I32_WRAP_I64).i64_const(*tag).mem(MemOp::I64Store, 0);
        }
        Op::CheckAddr(width) => b.check_range_const(L_ACC, *width),
        Op::CheckIndex(n, line, blob, end_ok) => {
            let file = b.layout.addr(Sym::Blob(*blob))?;
            b.c.local_get(L_ACC).i64_const(*n as i64).op(if *end_ok { I64_GT_U } else { I64_GE_U });
            b.c.if_().local_get(L_SP).global_set(G_SP);
            b.c.i64_const(file).i64_const(*line as i64).i64_const(*n as i64).local_get(L_ACC).call(F_INDEX).unreachable().end();
        }
        Op::ArenaUsed(counter) => {
            let a = b.layout.addr32(Sym::Static(*counter))?;
            b.c.i32_const(a).mem(MemOp::I64Load, 0);
            b.set_acc();
        }
        Op::ArenaNew(counter, elems, count, size) => {
            let ca = b.layout.addr32(Sym::Static(*counter))?;
            let ea = b.layout.addr(Sym::Static(*elems))?;
            b.c.i32_const(ca).mem(MemOp::I64Load, 0).local_set(L_T);
            b.c.local_get(L_ACC).i64_const(*count as i64).local_get(L_T).op(I64_SUB).op(I64_GT_U);
            b.c.if_().i64_const(0).local_set(L_ACC).else_();
            b.c.i32_const(ca).local_get(L_T).local_get(L_ACC).op(I64_ADD).mem(MemOp::I64Store, 0);
            b.c.i64_const(ea).local_get(L_T).i64_const(*size).op(I64_MUL).op(I64_ADD).local_set(L_T2);
            b.c.local_get(L_T2).op(I32_WRAP_I64).i32_const(0).local_get(L_ACC).i64_const(*size).op(I64_MUL).op(I32_WRAP_I64).memory_fill();
            b.c.local_get(L_T2).local_set(L_ACC).end();
        }
        Op::ZeroStatic(slot, size) => {
            let a = b.layout.addr32(Sym::Static(*slot))?;
            b.c.i32_const(a).i32_const(0).i32_const(*size as u32 as i32).memory_fill();
        }
        Op::ZeroStaticWord(slot) => {
            let a = b.layout.addr32(Sym::Static(*slot))?;
            b.c.i32_const(a).i64_const(0).mem(MemOp::I64Store, 0);
        }
        Op::AtomicLoad => {
            if b.sandbox {
                check_word(b, L_ACC);
            }
            b.acc32();
            b.c.atomic(Atomic::Load, 0);
            b.set_acc();
        }
        Op::AtomicCas => {
            let expected = b.pop_slot()?;
            let ptr = b.pop_slot()?;
            if b.sandbox {
                check_word(b, ptr);
            }
            b.c.local_get(ptr).op(I32_WRAP_I64).local_get(expected).local_get(L_ACC).atomic(Atomic::Cmpxchg, 0);
            b.c.local_get(expected).op(I64_EQ).op(I64_EXTEND_I32_U);
            b.set_acc();
        }
        Op::AtomicRmw(a) => {
            let ptr = b.pop_slot()?;
            if b.sandbox {
                check_word(b, ptr);
            }
            b.c.local_get(ptr).op(I32_WRAP_I64).local_get(L_ACC).atomic(*a, 0);
            if *a == Atomic::Store {
                b.c.local_get(ptr);
            }
            b.set_acc();
        }
        Op::Pause => {}
        Op::CopySet(copy) => {
            let src = b.pop_slot()?;
            let dst = b.pop_slot()?;
            if b.sandbox {
                if *copy {
                    b.check_range_var(src, L_ACC);
                }
                b.check_range_var(dst, L_ACC);
            }
            if *copy {
                b.c.local_get(dst).local_get(src).local_get(L_ACC).call(F_COPY);
            } else {
                b.c.local_get(L_ACC).op(I64_EQZ).op(I32_EQZ).if_();
                b.c.local_get(dst).op(I32_WRAP_I64).local_get(src).op(I32_WRAP_I64).local_get(L_ACC).op(I32_WRAP_I64).memory_fill().end();
                b.c.local_get(src).local_set(L_ACC);
            }
        }
        Op::Write => {
            let n = b.pop_slot()?;
            let p = b.pop_slot()?;
            b.c.local_get(p).local_get(n).call(F_WRITE).local_get(n);
            b.set_acc();
        }
        Op::Service => {
            let c3 = b.pop_slot()?;
            let c2 = b.pop_slot()?;
            let c1 = b.pop_slot()?;
            let c0 = b.pop_slot()?;
            b.c.local_get(L_SP).global_set(G_SP);
            b.c.local_get(c0).local_get(c1).local_get(c2).local_get(c3).call(F_CALL);
            b.set_acc();
        }
        Op::Epilogue => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn regions(ops: &[Op], labels: usize) -> R<Vec<(usize, usize, bool)>> {
        let (r, _, _) = structure(ops, labels)?;
        let mut v: Vec<_> = r.iter().map(|r| (r.start, r.end, r.is_loop)).collect();
        v.sort();
        Ok(v)
    }

    #[test]
    fn a_while_loop_is_a_loop_inside_the_block_of_its_end() {
        // top: cond; branch_zero end; body; continue -> top; jump top; end:
        let ops = [Op::Bind(0), Op::Imm(1), Op::BranchZero(1), Op::BranchNonzero(0), Op::Jump(0), Op::Bind(1), Op::Epilogue];
        assert_eq!(regions(&ops, 2), Ok(vec![(0, 5, true), (2, 5, false)]));
    }

    #[test]
    fn a_break_out_of_a_loop_starts_its_block_before_the_loop() {
        // for_range_test end; top: body; break -> end2 (after the outer end); jump top; end: ...; end2:
        let ops = [Op::ForRangeTest(-8, -16, false, false, 1), Op::Bind(0), Op::BranchZero(2), Op::Jump(0), Op::Bind(1), Op::Imm(0), Op::Bind(2)];
        assert_eq!(regions(&ops, 3), Ok(vec![(0, 4, false), (0, 6, false), (1, 4, true)]));
    }

    #[test]
    fn loops_that_overlap_become_one_loop_around_the_other() {
        let ops = [Op::Bind(0), Op::Bind(1), Op::Jump(0), Op::Jump(1)];
        assert_eq!(regions(&ops, 2), Ok(vec![(0, 4, true), (1, 4, true)]));
    }

    #[test]
    fn a_jump_into_a_loop_is_refused() {
        let ops = [Op::BranchZero(1), Op::Bind(0), Op::Bind(1), Op::Jump(0)];
        assert_eq!(regions(&ops, 2).err().as_deref(), Some("internal error: a jump into a loop, which wasm32 cannot structure"));
    }

    #[test]
    fn arguments_of_calls_go_to_memory_and_operands_to_slots() {
        let ops = [Op::Push, Op::Push, Op::Push, Op::Call(0), Op::DropArgs(2), Op::PopLeft, Op::Push, Op::Call(1), Op::DropArgs(1), Op::Call(2)];
        let kinds = classify_pushes(&ops).unwrap();
        assert_eq!(kinds[..3], [Some(Pushed::Slot), Some(Pushed::Memory), Some(Pushed::Memory)]);
        assert_eq!(kinds[6], Some(Pushed::Memory));
        assert_eq!(classify_pushes(&[Op::Push]).err().as_deref(), Some("internal error: a push nothing takes"));
        assert_eq!(classify_pushes(&[Op::PopSecond]).err().as_deref(), Some("internal error: a pop without a push"));
    }
}

/// Sandbox: the word at the address in local `at` lies in memory and on an 8-byte boundary.
fn check_word(b: &mut Body, at: u32) {
    b.check_range_const(at, 8);
    b.c.local_get(at).i64_const(7).op(I64_AND).op(I64_EQZ).op(I32_EQZ);
    b.fault_if(FAULT_BOUNDS, at);
}
