//! Code generator: accumulator-plus-stack lowering to position-independent x86-64 machine code.

use super::ast::*;
use super::sema::{ArenaOp, Checked, NameRef, SANDBOX_STATICS, StaticInit};
use super::types::*;
use crate::asm;
use crate::x86::regs::*;
use crate::x86::{Cc, Mem, Mn, Mode, Operand, Reg, Width, encode, text};

type R<T> = Result<T, String>;

/// Which entry stub to emit: the kernel one or a plain callable for in-process tests.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EntryKind {
    Boot,
    Host,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sym {
    Proc(usize),
    Stub(usize),
    Static(usize),
    Blob(usize),
    BssStart,
    StackTop,
}

#[derive(Clone, Copy, Debug)]
enum FixKind {
    Rel { end: usize },
    Abs { size: usize },
}

#[derive(Clone, Copy, Debug)]
struct Fixup {
    pos: usize,
    kind: FixKind,
    sym: Sym,
    addend: i64,
}

#[derive(Clone, Debug)]
pub struct Output {
    /// text, rodata and data; bss follows in memory and is not part of the blob.
    pub blob: Vec<u8>,
    pub bss_size: u64,
    pub symbols: Vec<(String, u64)>,
    pub listing: String,
    /// Absolute 64-bit fields: (position in blob, target offset from the blob start).
    pub abs_relocs: Vec<(usize, u64)>,
    pub text_size: usize,
}

struct Gen<'a> {
    c: &'a Checked,
    entry: EntryKind,
    code: Vec<u8>,
    listing: String,
    fixups: Vec<Fixup>,
    proc_offsets: Vec<Option<usize>>,
    stub_offsets: Vec<Option<usize>>,
    labels: Vec<Option<usize>>,
    label_refs: Vec<(usize, usize, usize)>,
    local_offsets: Vec<i64>,
    param_count: usize,
    loops: Vec<(usize, usize)>,
    epilogue: usize,
    /// Sandbox mode (ADR 0017): the static indices of `sys_low`, `sys_high` and `sys_trap`.
    sandbox: Option<[usize; 3]>,
    /// The current procedure's trap label, created by its first sandbox check.
    trap: Option<usize>,
    /// The static index of `sys_index`, which a failed index check calls through (ADR 0057).
    index_slot: usize,
    /// The current procedure's index checks: the label, the array's length and the line.
    index_sites: Vec<(usize, u64, u32)>,
    /// The blob of the current procedure's file name, set by its first index check.
    index_blob: usize,
}

/// With `sandbox`, every memory access through a place, `mem.copy` and `mem.set` is range-checked against `[sys_low, sys_high)`.
pub fn generate(c: &Checked, load_address: u64, stack_size: u64, entry: EntryKind, sandbox: bool) -> R<Output> {
    let sandbox = if sandbox {
        let mut slots = [0; 3];
        for (slot, name) in slots.iter_mut().zip(SANDBOX_STATICS) {
            *slot = c.statics.iter().position(|s| s.name == name).ok_or(format!("internal error: no {}", name))?;
        }
        Some(slots)
    } else {
        None
    };
    let index_slot = c.statics.iter().position(|s| s.name == "sys_index").ok_or("internal error: no sys_index")?;
    let mut g = Gen {
        c,
        entry,
        code: Vec::new(),
        listing: String::new(),
        fixups: Vec::new(),
        proc_offsets: vec![None; c.procs.len()],
        stub_offsets: vec![None; c.procs.len()],
        labels: Vec::new(),
        label_refs: Vec::new(),
        local_offsets: Vec::new(),
        param_count: 0,
        loops: Vec::new(),
        epilogue: 0,
        sandbox,
        index_slot,
        index_sites: Vec::new(),
        index_blob: 0,
        trap: None,
    };
    g.emit_entry()?;
    for i in 0..c.procs.len() {
        g.gen_proc(i)?;
    }
    g.finish(load_address, stack_size)
}

fn align_up(v: usize, a: usize) -> usize {
    v.div_ceil(a) * a
}

impl<'a> Gen<'a> {
    fn pos(&self) -> usize {
        self.code.len()
    }

    fn emit(&mut self, mn: Mn, ops: &[Operand]) -> R<crate::x86::Encoded> {
        let at = self.pos();
        let enc = encode(Mode::Long64, mn, ops, &mut self.code)?;
        self.listing.push_str(&format!("{:08X}  {}\n", at, text(mn, ops)));
        Ok(enc)
    }

    /// Emits an instruction whose rip-relative displacement refers to `sym`.
    fn emit_rip(&mut self, mn: Mn, ops: &[Operand], sym: Sym, addend: i64) -> R<()> {
        let at = self.pos();
        let enc = self.emit(mn, ops)?;
        let field = enc.disp.ok_or("internal error: no displacement field")?;
        self.fixups.push(Fixup { pos: at + field.pos, kind: FixKind::Rel { end: at + enc.len }, sym, addend });
        Ok(())
    }

    fn emit_call(&mut self, proc_idx: usize) -> R<()> {
        let at = self.pos();
        let enc = self.emit(Mn::Call, &[Operand::Rel(5)])?;
        let field = enc.rel.ok_or("internal error: no rel field")?;
        self.fixups.push(Fixup { pos: at + field.pos, kind: FixKind::Rel { end: at + enc.len }, sym: Sym::Proc(proc_idx), addend: 0 });
        Ok(())
    }

    fn new_label(&mut self) -> usize {
        self.labels.push(None);
        self.labels.len() - 1
    }

    fn bind(&mut self, label: usize) {
        self.labels[label] = Some(self.pos());
    }

    fn jmp(&mut self, label: usize) -> R<()> {
        let at = self.pos();
        let enc = self.emit(Mn::Jmp, &[Operand::Rel(5)])?;
        let field = enc.rel.ok_or("internal error: no rel field")?;
        self.label_refs.push((at + field.pos, at + enc.len, label));
        Ok(())
    }

    fn jcc(&mut self, cc: Cc, label: usize) -> R<()> {
        let at = self.pos();
        let enc = self.emit(Mn::Jcc(cc), &[Operand::Rel(6)])?;
        let field = enc.rel.ok_or("internal error: no rel field")?;
        self.label_refs.push((at + field.pos, at + enc.len, label));
        Ok(())
    }

    fn resolve_labels(&mut self) -> R<()> {
        for (pos, end, label) in std::mem::take(&mut self.label_refs) {
            let target = self.labels[label].ok_or("internal error: unbound label")?;
            let rel = target as i64 - end as i64;
            self.code[pos..pos + 4].copy_from_slice(&(rel as i32).to_le_bytes());
        }
        self.labels.clear();
        Ok(())
    }

    /// The trap label of the current procedure, created on first use.
    fn trap_label(&mut self) -> usize {
        match self.trap {
            Some(l) => l,
            None => {
                let l = self.new_label();
                self.trap = Some(l);
                l
            }
        }
    }

    /// Sandbox: jumps to the trap unless `[rax, rax + len)` lies in `[sys_low, sys_high)`; `len` is a width immediate or rdx.
    fn check_bounds(&mut self, len: Operand) -> R<()> {
        let Some([low, high, _]) = self.sandbox else { return Ok(()) };
        let trap = self.trap_label();
        self.emit_rip(Mn::Lea, &[Operand::Reg(RCX), Operand::Mem(Mem::rip(0))], Sym::Static(low), 0)?;
        self.emit(Mn::Cmp, &[Operand::Reg(RAX), Operand::Mem(Mem::at(RCX))])?;
        self.jcc(Cc::B, trap)?;
        self.emit_rip(Mn::Lea, &[Operand::Reg(RCX), Operand::Mem(Mem::rip(0))], Sym::Static(high), 0)?;
        self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::Mem(Mem::at(RCX))])?;
        self.emit(Mn::Sub, &[Operand::Reg(RCX), len])?;
        if matches!(len, Operand::Reg(_)) {
            self.jcc(Cc::B, trap)?;
        }
        self.emit(Mn::Cmp, &[Operand::Reg(RAX), Operand::Reg(RCX)])?;
        self.jcc(Cc::A, trap)
    }

    /// Sandbox: checks an access of `width` bytes at the address in rax.
    fn check_addr(&mut self, width: u64) -> R<()> {
        self.check_bounds(Operand::imm(width as i64))
    }

    /// Binds the trap label after the epilogue, `lea rcx, [rip + sys_trap]; call [rcx]`, if the procedure checked anything.
    fn emit_trap_block(&mut self) -> R<()> {
        let (Some(trap), Some([_, _, slot])) = (self.trap.take(), self.sandbox) else { return Ok(()) };
        self.bind(trap);
        self.emit_rip(Mn::Lea, &[Operand::Reg(RCX), Operand::Mem(Mem::rip(0))], Sym::Static(slot), 0)?;
        self.emit(Mn::Call, &[Operand::Mem(Mem::at(RCX))])?;
        Ok(())
    }

    /// Index check, with the index in rax: `cmp rax, n` and `jae` to a block of its own after the epilogue, or `ja` when the index may equal the length.
    fn check_index(&mut self, n: u64, line: u32, blob: usize, end_ok: bool) -> R<()> {
        if n <= 0x7FFF_FFFF {
            self.emit(Mn::Cmp, &[Operand::Reg(RAX), Operand::imm(n as i64)])?;
        } else {
            self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::imm_full(n as i64)])?;
            self.emit(Mn::Cmp, &[Operand::Reg(RAX), Operand::Reg(RCX)])?;
        }
        let label = self.new_label();
        self.index_sites.push((label, n, line));
        self.index_blob = blob;
        self.jcc(if end_ok { Cc::A } else { Cc::Ae }, label)
    }

    /// After the epilogue, one block per index check, `mov ecx, line; mov rdx, n; jmp tail`, and the tail, which pushes the index, the length, the line and the file's name and calls through `sys_index`.
    fn emit_index_blocks(&mut self) -> R<()> {
        if self.index_sites.is_empty() {
            return Ok(());
        }
        let sites = std::mem::take(&mut self.index_sites);
        let tail = self.new_label();
        for (label, n, line) in &sites {
            self.bind(*label);
            self.emit(Mn::Mov, &[Operand::Reg(ECX), Operand::imm(*line as i64)])?;
            self.emit(Mn::Mov, &[Operand::Reg(RDX), Operand::imm(*n as i64)])?;
            self.jmp(tail)?;
        }
        self.bind(tail);
        self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
        self.emit(Mn::Push, &[Operand::Reg(RDX)])?;
        self.emit(Mn::Push, &[Operand::Reg(RCX)])?;
        self.emit_rip(Mn::Lea, &[Operand::Reg(RAX), Operand::Mem(Mem::rip(0))], Sym::Blob(self.index_blob), 0)?;
        self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
        self.emit_rip(Mn::Lea, &[Operand::Reg(RCX), Operand::Mem(Mem::rip(0))], Sym::Static(self.index_slot), 0)?;
        self.emit(Mn::Call, &[Operand::Mem(Mem::at(RCX))])?;
        Ok(())
    }

    fn mov_imm(&mut self, v: u64) -> R<()> {
        if v == 0 {
            self.emit(Mn::Xor, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
        } else {
            self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::imm(v as i64)])?;
        }
        Ok(())
    }

    fn normalize(&mut self, ty: &Type) -> R<()> {
        match ty.plain() {
            Type::Int(IntKind::U8) => {
                self.emit(Mn::Movzx, &[Operand::Reg(EAX), Operand::Reg(AL)])?;
            }
            Type::Int(IntKind::U16) => {
                self.emit(Mn::Movzx, &[Operand::Reg(EAX), Operand::Reg(AX)])?;
            }
            Type::Int(IntKind::U32) => {
                self.emit(Mn::Mov, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
            }
            Type::Int(IntKind::I32) => {
                self.emit(Mn::Movsxd, &[Operand::Reg(RAX), Operand::Reg(EAX)])?;
            }
            _ => {}
        }
        Ok(())
    }

    fn emit_entry(&mut self) -> R<()> {
        self.listing.push_str("-- entry\n");
        match self.entry {
            EntryKind::Boot => {
                self.emit(Mn::Mov, &[Operand::Reg(RBX), Operand::Reg(RDI)])?;
                self.emit(Mn::Cld, &[])?;
                self.emit_rip(Mn::Lea, &[Operand::Reg(RDI), Operand::Mem(Mem::rip(0))], Sym::BssStart, 0)?;
                self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::imm(0)])?;
                self.emit(Mn::Xor, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
                self.emit(Mn::RepStosq, &[])?;
                self.emit_rip(Mn::Lea, &[Operand::Reg(RSP), Operand::Mem(Mem::rip(0))], Sym::StackTop, 0)?;
                self.emit(Mn::Push, &[Operand::Reg(RBX)])?;
                let entry = self.c.entry.ok_or("the kernel needs a kmain procedure")?;
                self.emit_call(entry)?;
                let halt = self.new_label();
                self.bind(halt);
                self.emit(Mn::Hlt, &[])?;
                self.jmp(halt)?;
                self.resolve_labels()?;
            }
            EntryKind::Host => {
                for r in [RBX, RBP, RDI, RSI, R12, R13, R14, R15] {
                    self.emit(Mn::Push, &[Operand::Reg(r)])?;
                }
                self.emit(Mn::Cld, &[])?;
                match self.c.entry {
                    Some(entry) => {
                        self.emit(Mn::Push, &[Operand::imm(0)])?;
                        self.emit_call(entry)?;
                        self.emit(Mn::Add, &[Operand::Reg(RSP), Operand::imm(8)])?;
                    }
                    None => {
                        self.emit(Mn::Xor, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
                    }
                }
                for r in [R15, R14, R13, R12, RSI, RDI, RBP, RBX] {
                    self.emit(Mn::Pop, &[Operand::Reg(r)])?;
                }
                self.emit(Mn::Ret, &[])?;
            }
        }
        Ok(())
    }

    fn gen_proc(&mut self, idx: usize) -> R<()> {
        let p = &self.c.procs[idx];
        if let Some(v) = p.vector {
            self.emit_stub(idx, v)?;
        }
        let p = &self.c.procs[idx];
        self.proc_offsets[idx] = Some(self.pos());
        self.listing.push_str(&format!("-- proc {}\n", p.name));
        match &p.body {
            ProcBody::Asm(body) => {
                let names: Vec<String> =
                    self.c.procs.iter().map(|p| p.name.clone()).chain(self.c.statics.iter().map(|s| s.name.clone())).collect();
                let a = asm::assemble(body, &format!("{}:{} (asm proc {})", p.file, p.line, p.name), Mode::Long64, 0, &|s| {
                    names.iter().any(|n| n == s)
                })?;
                let base = self.pos();
                self.code.extend_from_slice(&a.bytes);
                for line in a.listing.lines() {
                    self.listing.push_str(&format!("          {}\n", line));
                }
                for f in a.fixups {
                    let sym = self.symbol_by_name(&f.symbol)?;
                    let kind = match f.kind {
                        asm::FixupKind::Rel { end } => FixKind::Rel { end: base + end },
                        asm::FixupKind::Abs => FixKind::Abs { size: f.size },
                    };
                    self.fixups.push(Fixup { pos: base + f.pos, kind, sym, addend: f.addend });
                }
                Ok(())
            }
            ProcBody::Code(stmts) => {
                let stmts = stmts.clone();
                self.param_count = p.sig.params.len();
                let mut offset = 0i64;
                self.local_offsets.clear();
                for l in &p.locals {
                    let size = align_up(l.ty.size(&self.c.records, &self.c.unions) as usize, 8) as i64;
                    offset += size.max(8);
                    self.local_offsets.push(-offset);
                }
                let frame = align_up(offset as usize, 16) as i64;
                self.emit(Mn::Push, &[Operand::Reg(RBP)])?;
                self.emit(Mn::Mov, &[Operand::Reg(RBP), Operand::Reg(RSP)])?;
                if frame > 0 {
                    self.emit(Mn::Sub, &[Operand::Reg(RSP), Operand::imm(frame)])?;
                }
                self.epilogue = self.new_label();
                self.loops.clear();
                self.gen_block(&stmts)?;
                let epilogue = self.epilogue;
                self.bind(epilogue);
                self.emit(Mn::Mov, &[Operand::Reg(RSP), Operand::Reg(RBP)])?;
                self.emit(Mn::Pop, &[Operand::Reg(RBP)])?;
                self.emit(Mn::Ret, &[])?;
                self.emit_trap_block()?;
                self.emit_index_blocks()?;
                self.resolve_labels()
            }
        }
    }

    /// Emits the interrupt entry stub: uniform frame, call of the body, restore, iretq.
    fn emit_stub(&mut self, idx: usize, vector: u8) -> R<()> {
        const HAS_ERROR_CODE: [u8; 10] = [8, 10, 11, 12, 13, 14, 17, 21, 29, 30];
        self.stub_offsets[idx] = Some(self.pos());
        self.listing.push_str(&format!("-- handler stub for vector {}
", vector));
        if !HAS_ERROR_CODE.contains(&vector) {
            self.emit(Mn::Push, &[Operand::imm(0)])?;
        }
        self.emit(Mn::Push, &[Operand::imm(vector as i64)])?;
        for r in [RAX, RCX, RDX, RBX, RBP, RSI, RDI, R8, R9, R10, R11, R12, R13, R14, R15] {
            self.emit(Mn::Push, &[Operand::Reg(r)])?;
        }
        self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Reg(RSP)])?;
        self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
        self.emit(Mn::Cld, &[])?;
        self.emit_call(idx)?;
        self.emit(Mn::Add, &[Operand::Reg(RSP), Operand::imm(8)])?;
        for r in [R15, R14, R13, R12, R11, R10, R9, R8, RDI, RSI, RBP, RBX, RDX, RCX, RAX] {
            self.emit(Mn::Pop, &[Operand::Reg(r)])?;
        }
        self.emit(Mn::Add, &[Operand::Reg(RSP), Operand::imm(16)])?;
        self.emit(Mn::Iret, &[])?;
        Ok(())
    }

    fn symbol_by_name(&self, name: &str) -> R<Sym> {
        if let Some(i) = self.c.procs.iter().position(|p| p.name == name) {
            return Ok(Sym::Proc(i));
        }
        if let Some(i) = self.c.statics.iter().position(|s| s.name == name) {
            return Ok(Sym::Static(i));
        }
        Err(format!("unknown symbol '{}' in asm proc", name))
    }

    fn param_mem(&self, i: usize) -> Mem {
        Mem::at_disp(RBP, 16 + 8 * (self.param_count - 1 - i) as i64)
    }

    fn local_mem(&self, i: usize) -> Mem {
        Mem::at_disp(RBP, self.local_offsets[i])
    }

    fn gen_block(&mut self, stmts: &[Stmt]) -> R<()> {
        for s in stmts {
            self.gen_stmt(s)?;
        }
        Ok(())
    }

    fn gen_stmt(&mut self, s: &Stmt) -> R<()> {
        match &s.kind {
            StmtKind::Bind { value, .. } => {
                let slot = self.c.bind_slots[&s.id];
                let local_ty = self.local_type(slot);
                match value {
                    Some(v) => {
                        self.gen_expr(v)?;
                        self.emit(Mn::Mov, &[Operand::Mem(self.local_mem(slot)), Operand::Reg(RAX)])?;
                    }
                    None => {
                        let size = local_ty.size(&self.c.records, &self.c.unions);
                        if local_ty.is_value() {
                            self.emit(Mn::Mov, &[Operand::Mem(self.local_mem(slot).sized(Width::B64)), Operand::imm(0)])?;
                        } else {
                            self.emit(Mn::Lea, &[Operand::Reg(RDI), Operand::Mem(self.local_mem(slot))])?;
                            self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::imm(size as i64)])?;
                            self.emit(Mn::Xor, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
                            self.emit(Mn::RepStosb, &[])?;
                        }
                    }
                }
                Ok(())
            }
            StmtKind::Assign { target, value } => {
                if let Some(Type::Union(u)) = self.c.types.get(&value.id) {
                    return self.gen_union_lit(target, value, *u);
                }
                // A store to a local writes the whole 64-bit slot, as bindings do.
                let local = matches!(target.kind, ExprKind::Name(_)) && matches!(self.c.names.get(&target.id), Some(NameRef::Local(_)));
                let ty = if local { Type::u64() } else { self.storage_type(target) };
                let space = self.space_of(target);
                self.gen_addr(target)?;
                if !matches!(target.kind, ExprKind::Name(_)) {
                    self.check_addr(ty.width())?;
                }
                self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
                self.gen_expr(value)?;
                self.emit(Mn::Pop, &[Operand::Reg(RCX)])?;
                self.store(space, &ty)
            }
            StmtKind::If { arms, otherwise } => {
                let end = self.new_label();
                for (cond, body) in arms {
                    let next = self.new_label();
                    if let ExprKind::IsBind(subject, case, _) = &cond.kind {
                        self.gen_is_bind(cond, subject, case, next)?;
                    } else {
                        self.gen_expr(cond)?;
                        self.emit(Mn::Test, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
                        self.jcc(Cc::E, next)?;
                    }
                    self.gen_block(body)?;
                    self.jmp(end)?;
                    self.bind(next);
                }
                if let Some(b) = otherwise {
                    self.gen_block(b)?;
                }
                self.bind(end);
                Ok(())
            }
            StmtKind::While { cond, body } => {
                let top = self.new_label();
                let end = self.new_label();
                self.bind(top);
                self.gen_expr(cond)?;
                self.emit(Mn::Test, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
                self.jcc(Cc::E, end)?;
                self.loops.push((end, top));
                self.gen_block(body)?;
                self.loops.pop();
                self.jmp(top)?;
                self.bind(end);
                Ok(())
            }
            StmtKind::Loop { body } => {
                let top = self.new_label();
                let end = self.new_label();
                self.bind(top);
                self.loops.push((end, top));
                self.gen_block(body)?;
                self.loops.pop();
                self.jmp(top)?;
                self.bind(end);
                Ok(())
            }
            StmtKind::For { from, to, body, .. } => {
                let (counter, limit) = self.c.for_slots[&s.id];
                let signed = self.local_type(counter).int_kind().map(|k| k.signed()).unwrap_or(false);
                self.gen_expr(from)?;
                self.emit(Mn::Mov, &[Operand::Mem(self.local_mem(counter)), Operand::Reg(RAX)])?;
                self.gen_expr(to)?;
                self.emit(Mn::Mov, &[Operand::Mem(self.local_mem(limit)), Operand::Reg(RAX)])?;
                let top = self.new_label();
                let next = self.new_label();
                let end = self.new_label();
                self.bind(top);
                self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(self.local_mem(counter))])?;
                self.emit(Mn::Cmp, &[Operand::Reg(RAX), Operand::Mem(self.local_mem(limit))])?;
                self.jcc(if signed { Cc::Ge } else { Cc::Ae }, end)?;
                self.loops.push((end, next));
                self.gen_block(body)?;
                self.loops.pop();
                self.bind(next);
                self.emit(Mn::Inc, &[Operand::Mem(self.local_mem(counter).sized(Width::B64))])?;
                self.jmp(top)?;
                self.bind(end);
                Ok(())
            }
            StmtKind::Break => {
                let (end, _) = *self.loops.last().ok_or("internal error: break outside loop")?;
                self.jmp(end)
            }
            StmtKind::Continue => {
                let (_, next) = *self.loops.last().ok_or("internal error: continue outside loop")?;
                self.jmp(next)
            }
            StmtKind::Return(value) => {
                if let Some(v) = value {
                    self.gen_expr(v)?;
                }
                let epilogue = self.epilogue;
                self.jmp(epilogue)
            }
            StmtKind::Expr(e) => self.gen_expr(e),
            StmtKind::Locked { take, give, body, .. } => {
                self.gen_expr(take)?;
                self.gen_block(body)?;
                self.gen_expr(give)
            }
            StmtKind::Match { subject, arms, otherwise } => {
                let hidden = self.local_mem(self.c.match_slots[&s.id]);
                let u = self.gen_union_subject(subject)?;
                self.emit(Mn::Mov, &[Operand::Mem(hidden), Operand::Reg(RAX)])?;
                let end = self.new_label();
                for arm in arms {
                    let next = self.new_label();
                    self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(hidden)])?;
                    if let [case] = arm.cases.as_slice() {
                        let tag = self.case_index(u, case)?;
                        self.emit(Mn::Cmp, &[Operand::Mem(Mem::at(RAX).sized(Width::B64)), Operand::imm_full(tag)])?;
                        self.jcc(Cc::Ne, next)?;
                    } else {
                        let body = self.new_label();
                        for case in &arm.cases {
                            let tag = self.case_index(u, case)?;
                            self.emit(Mn::Cmp, &[Operand::Mem(Mem::at(RAX).sized(Width::B64)), Operand::imm_full(tag)])?;
                            self.jcc(Cc::E, body)?;
                        }
                        self.jmp(next)?;
                        self.bind(body);
                    }
                    if arm.bind.is_some() {
                        let bound = self.local_mem(self.c.arm_slots[&arm.id]);
                        self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at_disp(RAX, 8))])?;
                        self.emit(Mn::Mov, &[Operand::Mem(bound), Operand::Reg(RAX)])?;
                    }
                    self.gen_block(&arm.body)?;
                    self.jmp(end)?;
                    self.bind(next);
                }
                if let Some(b) = otherwise {
                    self.gen_block(b)?;
                }
                self.bind(end);
                Ok(())
            }
        }
    }

    /// `if u is Case(x) then`: jumps to `next` unless the tag matches, else copies the payload word into the slot of `x`.
    fn gen_is_bind(&mut self, cond: &Expr, subject: &Expr, case: &str, next: usize) -> R<()> {
        let u = self.gen_union_subject(subject)?;
        let tag = self.case_index(u, case)?;
        self.emit(Mn::Cmp, &[Operand::Mem(Mem::at(RAX).sized(Width::B64)), Operand::imm_full(tag)])?;
        self.jcc(Cc::Ne, next)?;
        let bound = self.local_mem(self.c.is_slots[&cond.id]);
        self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at_disp(RAX, 8))])?;
        self.emit(Mn::Mov, &[Operand::Mem(bound), Operand::Reg(RAX)])?;
        Ok(())
    }

    /// `place <- U.Case(e)`: the payload word at offset 8, then the tag word at offset 0.
    fn gen_union_lit(&mut self, target: &Expr, value: &Expr, u: usize) -> R<()> {
        let (case, payload) = match &value.kind {
            ExprKind::Field(_, case) => (case, None),
            ExprKind::Call(callee, args) => match (&callee.kind, args.as_slice()) {
                (ExprKind::Field(_, case), [a]) => (case, Some(a)),
                _ => return Err(format!("line {}: internal error: malformed union literal", value.line)),
            },
            _ => return Err(format!("line {}: internal error: malformed union literal", value.line)),
        };
        let tag = self.case_index(u, case)?;
        self.gen_addr(target)?;
        if !matches!(target.kind, ExprKind::Name(_)) {
            self.check_addr(self.c.unions[u].size)?;
        }
        self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
        if let Some(a) = payload {
            self.gen_expr(a)?;
            self.emit(Mn::Pop, &[Operand::Reg(RCX)])?;
            self.emit(Mn::Mov, &[Operand::Mem(Mem::at_disp(RCX, 8)), Operand::Reg(RAX)])?;
        } else {
            self.emit(Mn::Pop, &[Operand::Reg(RCX)])?;
        }
        self.emit(Mn::Mov, &[Operand::Mem(Mem::at(RCX).sized(Width::B64)), Operand::imm(tag)])?;
        Ok(())
    }

    /// Puts the address of the union behind a `match` or `is` operand into rax: a place's address or a pointer's value.
    fn gen_union_subject(&mut self, e: &Expr) -> R<usize> {
        match self.c.types[&e.id].clone() {
            Type::Union(u) => {
                self.gen_addr(e)?;
                if !matches!(e.kind, ExprKind::Name(_)) {
                    self.check_addr(self.c.unions[u].size)?;
                }
                Ok(u)
            }
            Type::Ptr(_, inner) => match *inner {
                Type::Union(u) => {
                    self.gen_expr(e)?;
                    self.check_addr(self.c.unions[u].size)?;
                    Ok(u)
                }
                _ => Err(format!("line {}: internal error: not a union", e.line)),
            },
            _ => Err(format!("line {}: internal error: not a union", e.line)),
        }
    }

    /// The tag of a case: its index in declaration order.
    fn case_index(&self, u: usize, case: &str) -> R<i64> {
        match self.c.unions[u].cases.iter().position(|(n, _)| n == case) {
            Some(k) => Ok(k as i64),
            None => Err(format!("internal error: union '{}' has no case '{}'", self.c.unions[u].name, case)),
        }
    }

    /// The declared type behind a place, which may be big-endian storage.
    fn storage_type(&self, e: &Expr) -> Type {
        match &e.kind {
            ExprKind::Name(_) => match self.c.names.get(&e.id) {
                Some(NameRef::Static(i)) => self.c.statics[*i].ty.clone(),
                _ => self.c.types[&e.id].clone(),
            },
            ExprKind::Field(base, field) => {
                let rec = match &self.c.types[&base.id] {
                    Type::Record(i) => Some(*i),
                    Type::Ptr(_, inner) => match inner.as_ref() {
                        Type::Record(i) => Some(*i),
                        _ => None,
                    },
                    Type::Str => Some(STR_RECORD),
                    _ => None,
                };
                rec.and_then(|r| self.c.records[r].fields.iter().find(|f| f.name == *field).map(|f| f.ty.clone()))
                    .unwrap_or_else(|| self.c.types[&e.id].clone())
            }
            ExprKind::Index(base, _) => match &self.c.types[&base.id] {
                Type::Ptr(_, inner) | Type::Array(inner, _) => (**inner).clone(),
                _ => self.c.types[&e.id].clone(),
            },
            ExprKind::Deref(p) => match &self.c.types[&p.id] {
                Type::Ptr(_, inner) => (**inner).clone(),
                _ => self.c.types[&e.id].clone(),
            },
            _ => self.c.types[&e.id].clone(),
        }
    }

    fn local_type(&self, slot: usize) -> Type {
        let proc_idx = self.current_proc();
        self.c.procs[proc_idx].locals[slot].ty.clone()
    }

    fn current_proc(&self) -> usize {
        self.proc_offsets.iter().rposition(|o| o.is_some()).unwrap_or(0)
    }

    fn space_of(&self, e: &Expr) -> Space {
        match &e.kind {
            ExprKind::Field(base, _) => match &self.c.types[&base.id] {
                Type::Ptr(s, _) => *s,
                Type::Record(_) => self.space_of(base),
                _ => Space::Mem,
            },
            ExprKind::Index(base, _) => match &self.c.types[&base.id] {
                Type::Ptr(s, _) => *s,
                Type::Array(..) => self.space_of(base),
                _ => Space::Mem,
            },
            ExprKind::Deref(p) => match &self.c.types[&p.id] {
                Type::Ptr(s, _) => *s,
                _ => Space::Mem,
            },
            _ => Space::Mem,
        }
    }

    /// Loads the value of type `ty` from the address (or port) in rax into rax.
    fn load(&mut self, space: Space, ty: &Type) -> R<()> {
        match space {
            Space::Port => {
                self.emit(Mn::Mov, &[Operand::Reg(DX), Operand::Reg(AX)])?;
                match ty.width() {
                    1 => {
                        self.emit(Mn::In, &[Operand::Reg(AL), Operand::Reg(DX)])?;
                        self.emit(Mn::Movzx, &[Operand::Reg(EAX), Operand::Reg(AL)])?;
                    }
                    2 => {
                        self.emit(Mn::In, &[Operand::Reg(AX), Operand::Reg(DX)])?;
                        self.emit(Mn::Movzx, &[Operand::Reg(EAX), Operand::Reg(AX)])?;
                    }
                    _ => {
                        self.emit(Mn::In, &[Operand::Reg(EAX), Operand::Reg(DX)])?;
                    }
                }
                Ok(())
            }
            _ => self.load_mem(Mem::at(RAX), ty),
        }
    }

    /// Loads the value of type `ty` from memory at `m` into rax, extended to 64 bits.
    fn load_mem(&mut self, m: Mem, ty: &Type) -> R<()> {
        match (ty.width(), ty.plain()) {
            (_, Type::Union(_)) => return Err("internal error: a union loaded as a value".to_string()),
            (1, _) => {
                self.emit(Mn::Movzx, &[Operand::Reg(EAX), Operand::Mem(m.sized(Width::B8))])?;
            }
            (2, Type::Int(IntKind::U16Be)) => {
                self.emit(Mn::Movzx, &[Operand::Reg(EAX), Operand::Mem(m.sized(Width::B16))])?;
                self.emit(Mn::Xchg, &[Operand::Reg(AL), Operand::Reg(AH)])?;
            }
            (4, Type::Int(IntKind::U32Be)) => {
                self.emit(Mn::Mov, &[Operand::Reg(EAX), Operand::Mem(m)])?;
                self.emit(Mn::Bswap, &[Operand::Reg(EAX)])?;
            }
            (2, _) => {
                self.emit(Mn::Movzx, &[Operand::Reg(EAX), Operand::Mem(m.sized(Width::B16))])?;
            }
            (4, Type::Int(IntKind::I32)) => {
                self.emit(Mn::Movsxd, &[Operand::Reg(RAX), Operand::Mem(m.sized(Width::B32))])?;
            }
            (4, _) => {
                self.emit(Mn::Mov, &[Operand::Reg(EAX), Operand::Mem(m)])?;
            }
            _ => {
                self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(m)])?;
            }
        }
        Ok(())
    }

    /// Stores rax to the address (or port) in rcx.
    fn store(&mut self, space: Space, ty: &Type) -> R<()> {
        let width = ty.width();
        if matches!(ty.plain(), Type::Union(_)) {
            return Err("internal error: a union stored as a value".to_string());
        }
        match space {
            Space::Port => {
                self.emit(Mn::Mov, &[Operand::Reg(DX), Operand::Reg(CX)])?;
                let a = match width {
                    1 => AL,
                    2 => AX,
                    _ => EAX,
                };
                self.emit(Mn::Out, &[Operand::Reg(DX), Operand::Reg(a)])?;
            }
            _ => {
                let m = Mem::at(RCX);
                match ty.plain() {
                    Type::Int(IntKind::U16Be) => {
                        self.emit(Mn::Xchg, &[Operand::Reg(AL), Operand::Reg(AH)])?;
                    }
                    Type::Int(IntKind::U32Be) => {
                        self.emit(Mn::Bswap, &[Operand::Reg(EAX)])?;
                    }
                    _ => {}
                }
                let a = match width {
                    1 => AL,
                    2 => AX,
                    4 => EAX,
                    _ => RAX,
                };
                self.emit(Mn::Mov, &[Operand::Mem(m), Operand::Reg(a)])?;
            }
        }
        Ok(())
    }

    /// Computes the address of an lvalue into rax.
    fn gen_addr(&mut self, e: &Expr) -> R<()> {
        match &e.kind {
            ExprKind::Name(_) => match self.c.names[&e.id] {
                NameRef::Local(i) => {
                    self.emit(Mn::Lea, &[Operand::Reg(RAX), Operand::Mem(self.local_mem(i))])?;
                }
                NameRef::Param(i) => {
                    self.emit(Mn::Lea, &[Operand::Reg(RAX), Operand::Mem(self.param_mem(i))])?;
                }
                NameRef::Static(i) => {
                    self.emit_rip(Mn::Lea, &[Operand::Reg(RAX), Operand::Mem(Mem::rip(0))], Sym::Static(i), 0)?;
                }
                NameRef::Arena(a) => {
                    let elems = self.c.arenas[a].elems;
                    self.emit_rip(Mn::Lea, &[Operand::Reg(RAX), Operand::Mem(Mem::rip(0))], Sym::Static(elems), 0)?;
                }
                _ => return Err(format!("line {}: internal error: not a place", e.line)),
            },
            ExprKind::Field(base, field) => {
                let bt = self.c.types[&base.id].clone();
                let rec = match &bt {
                    Type::Record(i) => {
                        self.gen_addr(base)?;
                        *i
                    }
                    Type::Ptr(_, inner) => {
                        self.gen_expr(base)?;
                        match inner.as_ref() {
                            Type::Record(i) => *i,
                            _ => return Err("internal error: field of non-record".to_string()),
                        }
                    }
                    Type::Str => {
                        self.gen_expr(base)?;
                        STR_RECORD
                    }
                    _ => return Err("internal error: field of non-record".to_string()),
                };
                let offset = self.c.records[rec].fields.iter().find(|f| f.name == *field).map(|f| f.offset).unwrap_or(0);
                if offset != 0 {
                    self.emit(Mn::Add, &[Operand::Reg(RAX), Operand::imm(offset as i64)])?;
                }
            }
            ExprKind::Index(base, index) => {
                let bt = self.c.types[&base.id].clone();
                let elem = match &bt {
                    Type::Ptr(_, inner) => {
                        self.gen_expr(base)?;
                        (**inner).clone()
                    }
                    Type::Array(inner, _) => {
                        self.gen_addr(base)?;
                        (**inner).clone()
                    }
                    _ => return Err("internal error: index of non-indexable".to_string()),
                };
                let size = elem.size(&self.c.records, &self.c.unions);
                if let Some(v) = self.c.consts.get(&index.id) {
                    let offset = v.wrapping_mul(size) as i64;
                    if offset != 0 {
                        self.emit(Mn::Add, &[Operand::Reg(RAX), Operand::imm(offset)])?;
                    }
                } else {
                    self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
                    self.gen_expr(index)?;
                    if let (Type::Array(_, n), Some(&(blob, line, end_ok))) = (&bt, self.c.index_checks.get(&e.id)) {
                        self.check_index(*n, line, blob, end_ok)?;
                    }
                    if size != 1 {
                        self.emit(Mn::Imul, &[Operand::Reg(RAX), Operand::Reg(RAX), Operand::imm(size as i64)])?;
                    }
                    self.emit(Mn::Pop, &[Operand::Reg(RCX)])?;
                    self.emit(Mn::Add, &[Operand::Reg(RAX), Operand::Reg(RCX)])?;
                }
            }
            ExprKind::Deref(p) => self.gen_expr(p)?,
            _ => return Err(format!("line {}: internal error: not a place", e.line)),
        }
        Ok(())
    }

    /// Evaluates an expression into rax.
    fn gen_expr(&mut self, e: &Expr) -> R<()> {
        if let Some(v) = self.c.consts.get(&e.id) {
            return self.mov_imm(*v);
        }
        let ty = self.c.types[&e.id].clone();
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Sizeof(_) => self.mov_imm(0),
            ExprKind::Str(_) | ExprKind::Embed(_) => {
                let blob = self.c.blob_refs[&e.id];
                self.emit_rip(Mn::Lea, &[Operand::Reg(RAX), Operand::Mem(Mem::rip(0))], Sym::Blob(blob), 0)
            }
            ExprKind::Name(_) => match self.c.names[&e.id] {
                NameRef::Local(i) => {
                    let lt = self.local_type(i).plain().clone();
                    self.load_mem(self.local_mem(i), &lt)
                }
                NameRef::Param(i) => {
                    self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(self.param_mem(i))])?;
                    Ok(())
                }
                NameRef::Static(i) => {
                    self.emit_rip(Mn::Lea, &[Operand::Reg(RAX), Operand::Mem(Mem::rip(0))], Sym::Static(i), 0)?;
                    let st = self.c.statics[i].ty.clone();
                    self.load(Space::Mem, &st)
                }
                NameRef::Proc(i) => self.emit_rip(Mn::Lea, &[Operand::Reg(RAX), Operand::Mem(Mem::rip(0))], Sym::Proc(i), 0),
                NameRef::Const => match self.c.blob_refs.get(&e.id) {
                    Some(b) => self.emit_rip(Mn::Lea, &[Operand::Reg(RAX), Operand::Mem(Mem::rip(0))], Sym::Blob(*b), 0),
                    None => self.mov_imm(0),
                },
                NameRef::Arena(_) => Err(format!("line {}: internal error: an arena used as a value", e.line)),
            },
            ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Deref(..) => {
                let space = self.space_of(e);
                let st = self.storage_type(e);
                self.gen_addr(e)?;
                self.check_addr(st.width())?;
                self.load(space, &st)
            }
            ExprKind::AddrOf(inner) => self.gen_addr(inner),
            ExprKind::Unary(op, inner) => {
                self.gen_expr(inner)?;
                if let (UnOp::Neg, Some(f)) = (op, ty.float_kind()) {
                    return self.float_neg(f);
                }
                match op {
                    UnOp::Neg => {
                        self.emit(Mn::Neg, &[Operand::Reg(RAX)])?;
                    }
                    UnOp::BitNot => {
                        self.emit(Mn::Not, &[Operand::Reg(RAX)])?;
                    }
                    UnOp::Not => {
                        self.emit(Mn::Xor, &[Operand::Reg(EAX), Operand::imm(1)])?;
                    }
                }
                self.normalize(&ty)
            }
            ExprKind::Binary(op, l, r) => self.gen_binary(*op, l, r, &ty),
            ExprKind::Cast(inner, _) => {
                self.gen_expr(inner)?;
                let from = self.c.types[&inner.id].clone();
                if from.is_float() || ty.is_float() {
                    return self.float_convert(&from, &ty);
                }
                self.normalize(&ty)
            }
            ExprKind::Trust(_, inner) => {
                self.gen_expr(inner)?;
                self.normalize(&ty)
            }
            ExprKind::Call(callee, args) => self.gen_call(e, callee, args),
            ExprKind::ArrayLit(_) => Err("internal error: array literal in expression".to_string()),
            ExprKind::Is(inner, case) => {
                let u = self.gen_union_subject(inner)?;
                let tag = self.case_index(u, case)?;
                self.emit(Mn::Cmp, &[Operand::Mem(Mem::at(RAX).sized(Width::B64)), Operand::imm_full(tag)])?;
                self.emit(Mn::Setcc(Cc::E), &[Operand::Reg(AL)])?;
                self.emit(Mn::Movzx, &[Operand::Reg(EAX), Operand::Reg(AL)])?;
                Ok(())
            }
            ExprKind::IsBind(..) => Err(format!("line {}: internal error: is with a binding outside a condition", e.line)),
        }
    }

    fn gen_binary(&mut self, op: BinOp, l: &Expr, r: &Expr, ty: &Type) -> R<()> {
        if op.is_logical() {
            let short = self.new_label();
            let end = self.new_label();
            self.gen_expr(l)?;
            self.emit(Mn::Test, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
            self.jcc(if op == BinOp::And { Cc::E } else { Cc::Ne }, short)?;
            self.gen_expr(r)?;
            self.emit(Mn::Test, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
            self.jcc(if op == BinOp::And { Cc::E } else { Cc::Ne }, short)?;
            self.mov_imm(if op == BinOp::And { 1 } else { 0 })?;
            self.jmp(end)?;
            self.bind(short);
            self.mov_imm(if op == BinOp::And { 0 } else { 1 })?;
            self.bind(end);
            return Ok(());
        }
        let lt = self.c.types[&l.id].clone();
        let signed = lt.int_kind().map(|k| k.signed()).unwrap_or(false);
        self.gen_expr(l)?;
        self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
        self.gen_expr(r)?;
        self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::Reg(RAX)])?;
        self.emit(Mn::Pop, &[Operand::Reg(RAX)])?;
        if let Some(f) = lt.float_kind() {
            return self.float_binary(op, f);
        }
        match op {
            BinOp::Add => {
                self.emit(Mn::Add, &[Operand::Reg(RAX), Operand::Reg(RCX)])?;
            }
            BinOp::Sub => {
                self.emit(Mn::Sub, &[Operand::Reg(RAX), Operand::Reg(RCX)])?;
            }
            BinOp::Mul => {
                self.emit(Mn::Imul, &[Operand::Reg(RAX), Operand::Reg(RCX)])?;
            }
            BinOp::Div | BinOp::Rem => {
                if signed {
                    self.emit(Mn::Cqo, &[])?;
                    self.emit(Mn::Idiv, &[Operand::Reg(RCX)])?;
                } else {
                    self.emit(Mn::Xor, &[Operand::Reg(EDX), Operand::Reg(EDX)])?;
                    self.emit(Mn::Div, &[Operand::Reg(RCX)])?;
                }
                if op == BinOp::Rem {
                    self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Reg(RDX)])?;
                }
            }
            BinOp::Shl => {
                self.emit(Mn::Shl, &[Operand::Reg(RAX), Operand::Reg(CL)])?;
            }
            BinOp::Shr => {
                self.emit(if signed { Mn::Sar } else { Mn::Shr }, &[Operand::Reg(RAX), Operand::Reg(CL)])?;
            }
            BinOp::BitAnd => {
                self.emit(Mn::And, &[Operand::Reg(RAX), Operand::Reg(RCX)])?;
            }
            BinOp::BitOr => {
                self.emit(Mn::Or, &[Operand::Reg(RAX), Operand::Reg(RCX)])?;
            }
            BinOp::BitXor => {
                self.emit(Mn::Xor, &[Operand::Reg(RAX), Operand::Reg(RCX)])?;
            }
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                self.emit(Mn::Cmp, &[Operand::Reg(RAX), Operand::Reg(RCX)])?;
                let cc = match (op, signed) {
                    (BinOp::Eq, _) => Cc::E,
                    (BinOp::Ne, _) => Cc::Ne,
                    (BinOp::Lt, true) => Cc::L,
                    (BinOp::Lt, false) => Cc::B,
                    (BinOp::Le, true) => Cc::Le,
                    (BinOp::Le, false) => Cc::Be,
                    (BinOp::Gt, true) => Cc::G,
                    (BinOp::Gt, false) => Cc::A,
                    (BinOp::Ge, true) => Cc::Ge,
                    (BinOp::Ge, false) => Cc::Ae,
                    _ => unreachable!(),
                };
                self.emit(Mn::Setcc(cc), &[Operand::Reg(AL)])?;
                self.emit(Mn::Movzx, &[Operand::Reg(EAX), Operand::Reg(AL)])?;
                return Ok(());
            }
            BinOp::And | BinOp::Or => unreachable!(),
        }
        self.normalize(ty)
    }

    fn gen_call(&mut self, e: &Expr, callee: &Expr, args: &[Expr]) -> R<()> {
        if let Some(op) = self.c.arena_ops.get(&e.id) {
            return self.gen_arena(*op, args);
        }
        if let Some(intr) = self.c.intrinsics.get(&e.id) {
            if intr.ns == "atomic" {
                return self.gen_atomic(intr.name, args);
            }
            if intr.ns == "float" {
                return self.gen_float(intr.name, args);
            }
            return self.gen_intrinsic(intr.name, args);
        }
        for a in args {
            self.gen_expr(a)?;
            self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
        }
        match self.c.names.get(&callee.id) {
            Some(NameRef::Proc(i)) if matches!(callee.kind, ExprKind::Name(_)) => {
                self.emit_call(*i)?;
            }
            _ => {
                self.gen_expr(callee)?;
                self.emit(Mn::Call, &[Operand::Reg(RAX)])?;
            }
        }
        if !args.is_empty() {
            self.emit(Mn::Add, &[Operand::Reg(RSP), Operand::imm(8 * args.len() as i64)])?;
        }
        Ok(())
    }

    /// Moves the value in rax into xmm`n`: `movq` for `f64`, `movd` for `f32`.
    fn to_xmm(&mut self, f: FloatKind, n: u8, r: Reg) -> R<()> {
        match f {
            FloatKind::F64 => self.emit(Mn::Movq, &[Operand::Xmm(n), Operand::Reg(Reg::new(r.code, Width::B64))]).map(|_| ()),
            FloatKind::F32 => self.emit(Mn::Movd, &[Operand::Xmm(n), Operand::Reg(Reg::new(r.code, Width::B32))]).map(|_| ()),
        }
    }

    /// Moves xmm0 back into rax; `movd` clears the upper half for `f32`.
    fn from_xmm0(&mut self, f: FloatKind) -> R<()> {
        match f {
            FloatKind::F64 => self.emit(Mn::Movq, &[Operand::Reg(RAX), Operand::Xmm(0)]).map(|_| ()),
            FloatKind::F32 => self.emit(Mn::Movd, &[Operand::Reg(EAX), Operand::Xmm(0)]).map(|_| ()),
        }
    }

    /// Unary minus of a floating-point value flips its sign bit (ADR 0111).
    fn float_neg(&mut self, f: FloatKind) -> R<()> {
        match f {
            FloatKind::F64 => {
                self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::imm(i64::MIN)])?;
                self.emit(Mn::Xor, &[Operand::Reg(RAX), Operand::Reg(RCX)])?;
            }
            FloatKind::F32 => {
                self.emit(Mn::Xor, &[Operand::Reg(EAX), Operand::imm(0x8000_0000)])?;
            }
        }
        Ok(())
    }

    /// An arithmetic operator or a comparison of floating-point values, the left one in rax and the right one in rcx.
    fn float_binary(&mut self, op: BinOp, f: FloatKind) -> R<()> {
        let d = f == FloatKind::F64;
        self.to_xmm(f, 0, RAX)?;
        self.to_xmm(f, 1, RCX)?;
        let arith = match op {
            BinOp::Add => Some(if d { Mn::Addsd } else { Mn::Addss }),
            BinOp::Sub => Some(if d { Mn::Subsd } else { Mn::Subss }),
            BinOp::Mul => Some(if d { Mn::Mulsd } else { Mn::Mulss }),
            BinOp::Div => Some(if d { Mn::Divsd } else { Mn::Divss }),
            _ => None,
        };
        if let Some(mn) = arith {
            self.emit(mn, &[Operand::Xmm(0), Operand::Xmm(1)])?;
            return self.from_xmm0(f);
        }
        let ucom = if d { Mn::Ucomisd } else { Mn::Ucomiss };
        // A less-than compares the right operand with the left one, so an unordered pair leaves the condition false.
        let (a, b, cc) = match op {
            BinOp::Lt => (1, 0, Cc::A),
            BinOp::Le => (1, 0, Cc::Ae),
            BinOp::Gt => (0, 1, Cc::A),
            BinOp::Ge => (0, 1, Cc::Ae),
            _ => (0, 1, Cc::E),
        };
        self.emit(ucom, &[Operand::Xmm(a), Operand::Xmm(b)])?;
        match op {
            BinOp::Eq => {
                self.emit(Mn::Setcc(Cc::E), &[Operand::Reg(AL)])?;
                self.emit(Mn::Setcc(Cc::Np), &[Operand::Reg(CL)])?;
                self.emit(Mn::And, &[Operand::Reg(AL), Operand::Reg(CL)])?;
            }
            BinOp::Ne => {
                self.emit(Mn::Setcc(Cc::Ne), &[Operand::Reg(AL)])?;
                self.emit(Mn::Setcc(Cc::P), &[Operand::Reg(CL)])?;
                self.emit(Mn::Or, &[Operand::Reg(AL), Operand::Reg(CL)])?;
            }
            _ => {
                self.emit(Mn::Setcc(cc), &[Operand::Reg(AL)])?;
            }
        }
        self.emit(Mn::Movzx, &[Operand::Reg(EAX), Operand::Reg(AL)])?;
        Ok(())
    }

    /// Loads the pattern of an `f64` constant into xmm1 through rcx.
    fn xmm1_f64(&mut self, x: f64) -> R<()> {
        self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::imm(x.to_bits() as i64)])?;
        self.emit(Mn::Movq, &[Operand::Xmm(1), Operand::Reg(RCX)]).map(|_| ())
    }

    /// `as` from or to floating point: integers round to nearest-even, floating point truncates and saturates into integers with NaN as 0.
    fn float_convert(&mut self, from: &Type, to: &Type) -> R<()> {
        match (from.float_kind(), to.float_kind()) {
            (Some(a), Some(b)) => {
                if a == b {
                    return Ok(());
                }
                self.to_xmm(a, 0, RAX)?;
                self.emit(if a == FloatKind::F32 { Mn::Cvtss2sd } else { Mn::Cvtsd2ss }, &[Operand::Xmm(0), Operand::Xmm(0)])?;
                self.from_xmm0(b)
            }
            (None, Some(b)) => {
                let (cvt, add) = if b == FloatKind::F64 { (Mn::Cvtsi2sd, Mn::Addsd) } else { (Mn::Cvtsi2ss, Mn::Addss) };
                if from.int_kind() == Some(IntKind::U64) {
                    // An unsigned value from 2^63 on is halved with its lowest bit kept, converted and doubled, which rounds once.
                    let big = self.new_label();
                    let done = self.new_label();
                    self.emit(Mn::Test, &[Operand::Reg(RAX), Operand::Reg(RAX)])?;
                    self.jcc(Cc::S, big)?;
                    self.emit(cvt, &[Operand::Xmm(0), Operand::Reg(RAX)])?;
                    self.jmp(done)?;
                    self.bind(big);
                    self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::Reg(RAX)])?;
                    self.emit(Mn::Shr, &[Operand::Reg(RCX), Operand::imm(1)])?;
                    self.emit(Mn::And, &[Operand::Reg(EAX), Operand::imm(1)])?;
                    self.emit(Mn::Or, &[Operand::Reg(RCX), Operand::Reg(RAX)])?;
                    self.emit(cvt, &[Operand::Xmm(0), Operand::Reg(RCX)])?;
                    self.emit(add, &[Operand::Xmm(0), Operand::Xmm(0)])?;
                    self.bind(done);
                } else {
                    self.emit(cvt, &[Operand::Xmm(0), Operand::Reg(RAX)])?;
                }
                self.from_xmm0(b)
            }
            (Some(a), None) => {
                let k = to.int_kind().map(IntKind::view).unwrap_or(IntKind::U64);
                if a == FloatKind::F32 {
                    self.to_xmm(a, 0, RAX)?;
                    self.emit(Mn::Cvtss2sd, &[Operand::Xmm(0), Operand::Xmm(0)])?;
                } else {
                    self.to_xmm(a, 0, RAX)?;
                }
                let (lo, hi, lo_v, hi_v): (f64, f64, u64, u64) = match k {
                    IntKind::U8 => (0.0, 255.0, 0, 255),
                    IntKind::U16 => (0.0, 65535.0, 0, 65535),
                    IntKind::U32 => (0.0, 4294967295.0, 0, 0xFFFF_FFFF),
                    IntKind::I32 => (-2147483648.0, 2147483647.0, i32::MIN as i64 as u64, i32::MAX as u64),
                    IntKind::I64 => (-9223372036854775808.0, 9223372036854775808.0, i64::MIN as u64, i64::MAX as u64),
                    _ => (0.0, 18446744073709551616.0, 0, u64::MAX),
                };
                let zero = self.new_label();
                let low = self.new_label();
                let high = self.new_label();
                let end = self.new_label();
                self.emit(Mn::Ucomisd, &[Operand::Xmm(0), Operand::Xmm(0)])?;
                self.jcc(Cc::P, zero)?;
                self.xmm1_f64(lo)?;
                self.emit(Mn::Ucomisd, &[Operand::Xmm(0), Operand::Xmm(1)])?;
                self.jcc(Cc::Be, low)?;
                self.xmm1_f64(hi)?;
                self.emit(Mn::Ucomisd, &[Operand::Xmm(0), Operand::Xmm(1)])?;
                self.jcc(Cc::Ae, high)?;
                if k == IntKind::U64 {
                    // From 2^63 on the value is converted less 2^63 and the top bit set again.
                    let small = self.new_label();
                    self.xmm1_f64(9223372036854775808.0)?;
                    self.emit(Mn::Ucomisd, &[Operand::Xmm(0), Operand::Xmm(1)])?;
                    self.jcc(Cc::B, small)?;
                    self.emit(Mn::Subsd, &[Operand::Xmm(0), Operand::Xmm(1)])?;
                    self.emit(Mn::Cvttsd2si, &[Operand::Reg(RAX), Operand::Xmm(0)])?;
                    self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::imm(i64::MIN)])?;
                    self.emit(Mn::Xor, &[Operand::Reg(RAX), Operand::Reg(RCX)])?;
                    self.jmp(end)?;
                    self.bind(small);
                }
                self.emit(Mn::Cvttsd2si, &[Operand::Reg(RAX), Operand::Xmm(0)])?;
                self.jmp(end)?;
                self.bind(zero);
                self.mov_imm(0)?;
                self.jmp(end)?;
                self.bind(low);
                self.mov_imm(lo_v)?;
                self.jmp(end)?;
                self.bind(high);
                self.mov_imm(hi_v)?;
                self.bind(end);
                self.normalize(to)
            }
            (None, None) => self.normalize(to),
        }
    }

    /// The `float.` intrinsics (ADR 0111); the flags and the rounding mode live in MXCSR, read and written through a stack slot.
    fn gen_float(&mut self, name: &str, args: &[Expr]) -> R<()> {
        let slot = Operand::Mem(Mem::at(RSP));
        let slot32 = Operand::Mem(Mem::at(RSP).sized(Width::B32));
        match name {
            "sqrt" | "sqrt32" => {
                let f = if name == "sqrt" { FloatKind::F64 } else { FloatKind::F32 };
                self.gen_expr(&args[0])?;
                self.to_xmm(f, 0, RAX)?;
                self.emit(if name == "sqrt" { Mn::Sqrtsd } else { Mn::Sqrtss }, &[Operand::Xmm(0), Operand::Xmm(0)])?;
                self.from_xmm0(f)
            }
            "bits" | "bits32" | "from_bits" | "from_bits32" => self.gen_expr(&args[0]),
            "flags" | "rounding" => {
                self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
                self.emit(Mn::Stmxcsr, &[slot])?;
                self.emit(Mn::Pop, &[Operand::Reg(RAX)])?;
                if name == "rounding" {
                    self.emit(Mn::Shr, &[Operand::Reg(EAX), Operand::imm(13)])?;
                    self.emit(Mn::And, &[Operand::Reg(EAX), Operand::imm(3)])?;
                } else {
                    self.emit(Mn::And, &[Operand::Reg(EAX), Operand::imm(0x3F)])?;
                }
                Ok(())
            }
            "clear_flags" => {
                self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
                self.emit(Mn::Stmxcsr, &[slot])?;
                self.emit(Mn::And, &[slot32, Operand::imm(!0x3F)])?;
                self.emit(Mn::Ldmxcsr, &[slot])?;
                self.emit(Mn::Pop, &[Operand::Reg(RAX)]).map(|_| ())
            }
            _ => {
                self.gen_expr(&args[0])?;
                self.emit(Mn::And, &[Operand::Reg(EAX), Operand::imm(3)])?;
                self.emit(Mn::Shl, &[Operand::Reg(EAX), Operand::imm(13)])?;
                self.emit(Mn::Mov, &[Operand::Reg(ECX), Operand::Reg(EAX)])?;
                self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
                self.emit(Mn::Stmxcsr, &[slot])?;
                self.emit(Mn::And, &[slot32, Operand::imm(!0x6000)])?;
                self.emit(Mn::Or, &[slot32, Operand::Reg(ECX)])?;
                self.emit(Mn::Ldmxcsr, &[slot])?;
                self.emit(Mn::Pop, &[Operand::Reg(RAX)]).map(|_| ())
            }
        }
    }

    /// The `arena.` intrinsics (ADR 0020); they address the arena statics by name and need no sandbox checks.
    fn gen_arena(&mut self, op: ArenaOp, args: &[Expr]) -> R<()> {
        match op {
            ArenaOp::Used(a) => {
                let counter = self.c.arenas[a].counter;
                self.emit_rip(Mn::Lea, &[Operand::Reg(RAX), Operand::Mem(Mem::rip(0))], Sym::Static(counter), 0)?;
                self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at(RAX))])?;
            }
            ArenaOp::New(a) => {
                let (counter, elems, count) = (self.c.arenas[a].counter, self.c.arenas[a].elems, self.c.arenas[a].count);
                let size = self.c.arenas[a].elem.size(&self.c.records, &self.c.unions) as i64;
                match args.get(1) {
                    Some(n) => self.gen_expr(n)?,
                    None => self.mov_imm(1)?,
                }
                let full = self.new_label();
                let done = self.new_label();
                self.emit_rip(Mn::Lea, &[Operand::Reg(RCX), Operand::Mem(Mem::rip(0))], Sym::Static(counter), 0)?;
                self.emit(Mn::Mov, &[Operand::Reg(RDX), Operand::imm(count as i64)])?;
                self.emit(Mn::Sub, &[Operand::Reg(RDX), Operand::Mem(Mem::at(RCX))])?;
                self.emit(Mn::Cmp, &[Operand::Reg(RAX), Operand::Reg(RDX)])?;
                self.jcc(Cc::A, full)?;
                self.emit(Mn::Mov, &[Operand::Reg(RDX), Operand::Mem(Mem::at(RCX))])?;
                self.emit(Mn::Add, &[Operand::Mem(Mem::at(RCX)), Operand::Reg(RAX)])?;
                self.emit(Mn::Imul, &[Operand::Reg(RCX), Operand::Reg(RAX), Operand::imm(size)])?;
                self.emit(Mn::Imul, &[Operand::Reg(RAX), Operand::Reg(RDX), Operand::imm(size)])?;
                self.emit_rip(Mn::Lea, &[Operand::Reg(RDI), Operand::Mem(Mem::rip(0))], Sym::Static(elems), 0)?;
                self.emit(Mn::Add, &[Operand::Reg(RDI), Operand::Reg(RAX)])?;
                self.emit(Mn::Mov, &[Operand::Reg(RDX), Operand::Reg(RDI)])?;
                self.emit(Mn::Xor, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
                self.emit(Mn::RepStosb, &[])?;
                self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Reg(RDX)])?;
                self.jmp(done)?;
                self.bind(full);
                self.emit(Mn::Xor, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
                self.bind(done);
            }
            ArenaOp::Reset(l) => {
                let c = self.c;
                let life = &c.lifetimes[l];
                for &root in &life.roots {
                    let size = self.c.statics[root].size as i64;
                    self.emit_rip(Mn::Lea, &[Operand::Reg(RDI), Operand::Mem(Mem::rip(0))], Sym::Static(root), 0)?;
                    self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::imm(size)])?;
                    self.emit(Mn::Xor, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
                    self.emit(Mn::RepStosb, &[])?;
                }
                for &a in &life.arenas {
                    let counter = self.c.arenas[a].counter;
                    self.emit_rip(Mn::Lea, &[Operand::Reg(RAX), Operand::Mem(Mem::rip(0))], Sym::Static(counter), 0)?;
                    self.emit(Mn::Mov, &[Operand::Mem(Mem::at(RAX).sized(Width::B64)), Operand::imm(0)])?;
                }
            }
        }
        Ok(())
    }

    /// Sandbox: the word at rax lies in the program and on an 8-byte boundary.
    fn check_word(&mut self) -> R<()> {
        if self.sandbox.is_none() {
            return Ok(());
        }
        self.check_addr(8)?;
        let trap = self.trap_label();
        self.emit(Mn::Test, &[Operand::Reg(AL), Operand::imm(7)])?;
        self.jcc(Cc::Ne, trap)
    }

    /// The `atomic.` intrinsics (ADR 0066): a load, xchg for store and swap, lock xadd and lock cmpxchg, the pointer in rax and the value in rdx.
    fn gen_atomic(&mut self, name: &str, args: &[Expr]) -> R<()> {
        self.gen_expr(&args[0])?;
        if name == "load" {
            self.check_word()?;
            return self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at(RAX))]).map(|_| ());
        }
        self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
        if name == "cas" {
            self.gen_expr(&args[1])?;
            self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
            self.gen_expr(&args[2])?;
            self.emit(Mn::Mov, &[Operand::Reg(RDX), Operand::Reg(RAX)])?;
            self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at_disp(RSP, 8))])?;
            self.check_word()?;
            self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::Reg(RAX)])?;
            self.emit(Mn::Pop, &[Operand::Reg(RAX)])?;
            self.emit(Mn::Add, &[Operand::Reg(RSP), Operand::imm(8)])?;
            self.emit(Mn::LockCmpxchg, &[Operand::Mem(Mem::at(RCX)), Operand::Reg(RDX)])?;
            self.emit(Mn::Setcc(Cc::E), &[Operand::Reg(AL)])?;
            return self.emit(Mn::Movzx, &[Operand::Reg(EAX), Operand::Reg(AL)]).map(|_| ());
        }
        self.gen_expr(&args[1])?;
        self.emit(Mn::Mov, &[Operand::Reg(RDX), Operand::Reg(RAX)])?;
        self.emit(Mn::Pop, &[Operand::Reg(RAX)])?;
        self.check_word()?;
        if name == "add" {
            self.emit(Mn::LockXadd, &[Operand::Mem(Mem::at(RAX)), Operand::Reg(RDX)])?;
        } else {
            self.emit(Mn::Xchg, &[Operand::Mem(Mem::at(RAX)), Operand::Reg(RDX)])?;
        }
        if name != "store" {
            self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Reg(RDX)])?;
        }
        Ok(())
    }

    fn gen_intrinsic(&mut self, name: &str, args: &[Expr]) -> R<()> {
        match name {
            "hlt" => self.emit(Mn::Hlt, &[]).map(|_| ()),
            "cli" => self.emit(Mn::Cli, &[]).map(|_| ()),
            "sti" => self.emit(Mn::Sti, &[]).map(|_| ()),
            "pause" => self.emit(Mn::Pause, &[]).map(|_| ()),
            "lgdt" | "lidt" | "invlpg" => {
                self.gen_expr(&args[0])?;
                let mn = match name {
                    "lgdt" => Mn::Lgdt,
                    "lidt" => Mn::Lidt,
                    _ => Mn::Invlpg,
                };
                self.emit(mn, &[Operand::Mem(Mem::at(RAX))]).map(|_| ())
            }
            "cr3" => self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Cr(3)]).map(|_| ()),
            "cr2" => self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Cr(2)]).map(|_| ()),
            "set_cr3" => {
                self.gen_expr(&args[0])?;
                self.emit(Mn::Mov, &[Operand::Cr(3), Operand::Reg(RAX)]).map(|_| ())
            }
            "rdtsc" | "rdmsr" => {
                if name == "rdmsr" {
                    self.gen_expr(&args[0])?;
                    self.emit(Mn::Mov, &[Operand::Reg(ECX), Operand::Reg(EAX)])?;
                    self.emit(Mn::Rdmsr, &[])?;
                } else {
                    self.emit(Mn::Rdtsc, &[])?;
                }
                self.emit(Mn::Shl, &[Operand::Reg(RDX), Operand::imm(32)])?;
                self.emit(Mn::Mov, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
                self.emit(Mn::Or, &[Operand::Reg(RAX), Operand::Reg(RDX)]).map(|_| ())
            }
            "wrmsr" => {
                self.gen_expr(&args[1])?;
                self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
                self.gen_expr(&args[0])?;
                self.emit(Mn::Mov, &[Operand::Reg(ECX), Operand::Reg(EAX)])?;
                self.emit(Mn::Pop, &[Operand::Reg(RAX)])?;
                self.emit(Mn::Mov, &[Operand::Reg(RDX), Operand::Reg(RAX)])?;
                self.emit(Mn::Shr, &[Operand::Reg(RDX), Operand::imm(32)])?;
                self.emit(Mn::Wrmsr, &[]).map(|_| ())
            }
            "copy" | "set" => {
                self.gen_expr(&args[0])?;
                self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
                self.gen_expr(&args[1])?;
                self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
                self.gen_expr(&args[2])?;
                if self.sandbox.is_some() {
                    self.emit(Mn::Mov, &[Operand::Reg(RDX), Operand::Reg(RAX)])?;
                    if name == "copy" {
                        self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at(RSP))])?;
                        self.check_bounds(Operand::Reg(RDX))?;
                    }
                    self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at_disp(RSP, 8))])?;
                    self.check_bounds(Operand::Reg(RDX))?;
                    self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Reg(RDX)])?;
                }
                self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::Reg(RAX)])?;
                if name == "copy" {
                    self.emit(Mn::Pop, &[Operand::Reg(RSI)])?;
                    self.emit(Mn::Pop, &[Operand::Reg(RDI)])?;
                    self.emit(Mn::RepMovsb, &[]).map(|_| ())
                } else {
                    self.emit(Mn::Pop, &[Operand::Reg(RAX)])?;
                    self.emit(Mn::Pop, &[Operand::Reg(RDI)])?;
                    self.emit(Mn::RepStosb, &[]).map(|_| ())
                }
            }
            "write" => {
                self.gen_expr(&args[0])?;
                self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
                self.gen_expr(&args[1])?;
                self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
                let slot = self.c.statics.iter().position(|s| s.name == "sys_services").ok_or("internal error: no sys_services")?;
                self.emit_rip(Mn::Lea, &[Operand::Reg(RAX), Operand::Mem(Mem::rip(0))], Sym::Static(slot), 0)?;
                self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at(RAX))])?;
                self.emit(Mn::Call, &[Operand::Reg(RAX)])?;
                self.emit(Mn::Add, &[Operand::Reg(RSP), Operand::imm(16)]).map(|_| ())
            }
            "call" => {
                // The four arguments go on the stack as for a call, and the call goes through the slot sys_call.
                for a in args.iter().take(4) {
                    self.gen_expr(a)?;
                    self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
                }
                let slot = self.c.statics.iter().position(|s| s.name == "sys_call").ok_or("internal error: no sys_call")?;
                self.emit_rip(Mn::Lea, &[Operand::Reg(RAX), Operand::Mem(Mem::rip(0))], Sym::Static(slot), 0)?;
                self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at(RAX))])?;
                self.emit(Mn::Call, &[Operand::Reg(RAX)])?;
                self.emit(Mn::Add, &[Operand::Reg(RSP), Operand::imm(32)]).map(|_| ())
            }
            other => Err(format!("internal error: intrinsic {} not lowered", other)),
        }
    }

    fn finish(mut self, load_address: u64, stack_size: u64) -> R<Output> {
        let text_size = self.code.len();
        let mut blob = std::mem::take(&mut self.code);
        let mut symbols: Vec<(String, u64)> = Vec::new();
        for (i, p) in self.c.procs.iter().enumerate() {
            symbols.push((p.name.clone(), self.proc_offsets[i].unwrap_or(0) as u64));
            if let Some(s) = self.stub_offsets[i] {
                symbols.push((format!("{}.stub", p.name), s as u64));
            }
        }

        let mut blob_offsets = Vec::new();
        blob.resize(align_up(blob.len(), 8), 0);
        for (i, b) in self.c.blobs.iter().enumerate() {
            blob_offsets.push(blob.len());
            blob.extend_from_slice(&(b.len() as u64).to_le_bytes());
            blob.extend_from_slice(b);
            blob.resize(align_up(blob.len(), 8), 0);
            symbols.push((format!("blob.{}", i), blob_offsets[i] as u64));
        }

        let mut static_offsets: Vec<usize> = vec![0; self.c.statics.len()];
        let mut data_fixups: Vec<Fixup> = Vec::new();
        for (i, s) in self.c.statics.iter().enumerate() {
            match &s.init {
                StaticInit::Zero => {}
                StaticInit::Bytes(bytes) => {
                    blob.resize(align_up(blob.len(), 8), 0);
                    static_offsets[i] = blob.len();
                    blob.extend_from_slice(bytes);
                    blob.resize(static_offsets[i] + s.size as usize, 0);
                }
                StaticInit::Blob(b) => {
                    blob.resize(align_up(blob.len(), 8), 0);
                    static_offsets[i] = blob.len();
                    data_fixups.push(Fixup { pos: blob.len(), kind: FixKind::Abs { size: 8 }, sym: Sym::Blob(*b), addend: 0 });
                    blob.extend_from_slice(&[0u8; 8]);
                }
                StaticInit::Proc(p) => {
                    blob.resize(align_up(blob.len(), 8), 0);
                    static_offsets[i] = blob.len();
                    data_fixups.push(Fixup { pos: blob.len(), kind: FixKind::Abs { size: 8 }, sym: Sym::Proc(*p), addend: 0 });
                    blob.extend_from_slice(&[0u8; 8]);
                }
                StaticInit::HandlerTable => {
                    blob.resize(align_up(blob.len(), 8), 0);
                    static_offsets[i] = blob.len();
                    for (p, info) in self.c.procs.iter().enumerate() {
                        if let Some(v) = info.vector {
                            let pos = blob.len() + v as usize * 8;
                            data_fixups.push(Fixup { pos, kind: FixKind::Abs { size: 8 }, sym: Sym::Stub(p), addend: 0 });
                        }
                    }
                    blob.extend_from_slice(&[0u8; 2048]);
                }
                StaticInit::KernelEnd => {
                    blob.resize(align_up(blob.len(), 8), 0);
                    static_offsets[i] = blob.len();
                    data_fixups.push(Fixup { pos: blob.len(), kind: FixKind::Abs { size: 8 }, sym: Sym::StackTop, addend: 0 });
                    blob.extend_from_slice(&[0u8; 8]);
                }
            }
        }
        blob.resize(align_up(blob.len(), 16), 0);
        let bss_start = blob.len();
        let mut bss_cursor = bss_start;
        for (i, s) in self.c.statics.iter().enumerate() {
            if matches!(s.init, StaticInit::Zero) {
                bss_cursor = align_up(bss_cursor, 8);
                static_offsets[i] = bss_cursor;
                bss_cursor += s.size as usize;
            }
            symbols.push((s.name.clone(), static_offsets[i] as u64));
        }
        bss_cursor = align_up(bss_cursor, 16);
        let stack_top = bss_cursor + stack_size as usize;
        let bss_size = (stack_top - bss_start) as u64;
        symbols.push(("bss_start".to_string(), bss_start as u64));
        symbols.push(("stack_top".to_string(), stack_top as u64));

        let resolve = |sym: Sym| -> usize {
            match sym {
                Sym::Proc(i) => self.proc_offsets[i].unwrap_or(0),
                Sym::Stub(i) => self.stub_offsets[i].unwrap_or(0),
                Sym::Static(i) => static_offsets[i],
                Sym::Blob(i) => blob_offsets[i],
                Sym::BssStart => bss_start,
                Sym::StackTop => stack_top,
            }
        };
        let mut abs_relocs = Vec::new();
        for f in self.fixups.iter().chain(data_fixups.iter()) {
            let target = resolve(f.sym) as i64 + f.addend;
            match f.kind {
                FixKind::Rel { end } => {
                    let rel = target - end as i64;
                    blob[f.pos..f.pos + 4].copy_from_slice(&(rel as i32).to_le_bytes());
                }
                FixKind::Abs { size } => {
                    let value = load_address as i64 + target;
                    if size == 8 {
                        blob[f.pos..f.pos + 8].copy_from_slice(&value.to_le_bytes());
                        abs_relocs.push((f.pos, target as u64));
                    } else {
                        if value < 0 || value > u32::MAX as i64 {
                            return Err("32-bit absolute fixup out of range".to_string());
                        }
                        blob[f.pos..f.pos + 4].copy_from_slice(&(value as u32).to_le_bytes());
                    }
                }
            }
        }
        if self.entry == EntryKind::Boot {
            let qwords = bss_size.div_ceil(8) as i64;
            patch_entry_bss_count(&mut blob, qwords)?;
        }
        symbols.sort_by_key(|(_, v)| *v);
        Ok(Output { blob, bss_size, symbols, listing: std::mem::take(&mut self.listing), abs_relocs, text_size })
    }
}

/// The boot stub starts with `mov rbx, rdi; cld; lea rdi, [rip+x]` followed by `mov rcx, imm32` whose immediate is patched here.
fn patch_entry_bss_count(blob: &mut [u8], qwords: i64) -> R<()> {
    let expect = [0x48, 0x89, 0xFB, 0xFC, 0x48, 0x8D, 0x3D];
    if blob.len() < 18 || blob[..7] != expect || blob[11..14] != [0x48, 0xC7, 0xC1] {
        return Err("internal error: unexpected entry stub shape".to_string());
    }
    if qwords < 0 || qwords > i32::MAX as i64 {
        return Err("bss too large".to_string());
    }
    blob[14..18].copy_from_slice(&(qwords as i32).to_le_bytes());
    Ok(())
}

