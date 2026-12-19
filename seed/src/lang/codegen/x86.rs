//! The x86-64 emitter: the accumulator is rax, the second operand rcx, the stack the machine's (ADR 0129).

use super::{Emitter, FixKind, Fixup, R, Sym};
use crate::asm;
use crate::lang::ast::{BinOp, Space, UnOp};
use crate::lang::types::*;
use crate::x86::regs::*;
use crate::x86::{Cc, Mem, Mn, Mode, Operand, Reg, Width, encode, text};

pub(super) struct X86 {
    code: Vec<u8>,
    listing: String,
    fixups: Vec<Fixup>,
    labels: Vec<Option<usize>>,
    label_refs: Vec<(usize, usize, usize)>,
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

impl X86 {
    pub(super) fn new(sandbox: Option<[usize; 3]>, index_slot: usize) -> X86 {
        X86 {
            code: Vec::new(),
            listing: String::new(),
            fixups: Vec::new(),
            labels: Vec::new(),
            label_refs: Vec::new(),
            sandbox,
            trap: None,
            index_slot,
            index_sites: Vec::new(),
            index_blob: 0,
        }
    }

    fn emit(&mut self, mn: Mn, ops: &[Operand]) -> R<crate::x86::Encoded> {
        let at = self.code.len();
        let enc = encode(Mode::Long64, mn, ops, &mut self.code)?;
        self.listing.push_str(&format!("{:08X}  {}\n", at, text(mn, ops)));
        Ok(enc)
    }

    /// Emits an instruction whose rip-relative displacement refers to `sym`.
    fn emit_rip(&mut self, mn: Mn, ops: &[Operand], sym: Sym, addend: i64) -> R<()> {
        let at = self.code.len();
        let enc = self.emit(mn, ops)?;
        let field = enc.disp.ok_or("internal error: no displacement field")?;
        self.fixups.push(Fixup { pos: at + field.pos, kind: FixKind::Rel { end: at + enc.len }, sym, addend });
        Ok(())
    }

    fn lea_sym(&mut self, r: Reg, sym: Sym) -> R<()> {
        self.emit_rip(Mn::Lea, &[Operand::Reg(r), Operand::Mem(Mem::rip(0))], sym, 0)
    }

    fn jcc(&mut self, cc: Cc, label: usize) -> R<()> {
        let at = self.code.len();
        let enc = self.emit(Mn::Jcc(cc), &[Operand::Rel(6)])?;
        let field = enc.rel.ok_or("internal error: no rel field")?;
        self.label_refs.push((at + field.pos, at + enc.len, label));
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
        self.lea_sym(RCX, Sym::Static(low))?;
        self.emit(Mn::Cmp, &[Operand::Reg(RAX), Operand::Mem(Mem::at(RCX))])?;
        self.jcc(Cc::B, trap)?;
        self.lea_sym(RCX, Sym::Static(high))?;
        self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::Mem(Mem::at(RCX))])?;
        self.emit(Mn::Sub, &[Operand::Reg(RCX), len])?;
        if matches!(len, Operand::Reg(_)) {
            self.jcc(Cc::B, trap)?;
        }
        self.emit(Mn::Cmp, &[Operand::Reg(RAX), Operand::Reg(RCX)])?;
        self.jcc(Cc::A, trap)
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

    /// Binds the trap label after the epilogue, `lea rcx, [rip + sys_trap]; call [rcx]`, if the procedure checked anything.
    fn emit_trap_block(&mut self) -> R<()> {
        let (Some(trap), Some([_, _, slot])) = (self.trap.take(), self.sandbox) else { return Ok(()) };
        self.bind(trap);
        self.lea_sym(RCX, Sym::Static(slot))?;
        self.emit(Mn::Call, &[Operand::Mem(Mem::at(RCX))])?;
        Ok(())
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
            self.jump(tail)?;
        }
        self.bind(tail);
        self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
        self.emit(Mn::Push, &[Operand::Reg(RDX)])?;
        self.emit(Mn::Push, &[Operand::Reg(RCX)])?;
        self.lea_sym(RAX, Sym::Blob(self.index_blob))?;
        self.emit(Mn::Push, &[Operand::Reg(RAX)])?;
        self.lea_sym(RCX, Sym::Static(self.index_slot))?;
        self.emit(Mn::Call, &[Operand::Mem(Mem::at(RCX))])?;
        Ok(())
    }

    /// Loads the value of type `ty` from memory at `m` into rax, extended to 64 bits.
    fn load_mem(&mut self, m: Mem, ty: &Type) -> R<()> {
        match (ty.width(), ty.plain()) {
            (_, Type::Union(_)) => return Err("internal error: a union loaded as a value".to_string()),
            (1, Type::Int(IntKind::I8)) => {
                self.emit(Mn::Movsx, &[Operand::Reg(RAX), Operand::Mem(m.sized(Width::B8))])?;
            }
            (1, _) => {
                self.emit(Mn::Movzx, &[Operand::Reg(EAX), Operand::Mem(m.sized(Width::B8))])?;
            }
            (2, Type::Int(IntKind::I16)) => {
                self.emit(Mn::Movsx, &[Operand::Reg(RAX), Operand::Mem(m.sized(Width::B16))])?;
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

    /// Loads the pattern of an `f64` constant into xmm1 through rcx.
    fn xmm1_f64(&mut self, x: f64) -> R<()> {
        self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::imm(x.to_bits() as i64)])?;
        self.emit(Mn::Movq, &[Operand::Xmm(1), Operand::Reg(RCX)]).map(|_| ())
    }

    /// Loads a static slot's word into rax and calls through it; the arguments are already pushed.
    fn call_slot(&mut self, slot: usize, args: i64) -> R<()> {
        self.lea_sym(RAX, Sym::Static(slot))?;
        self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at(RAX))])?;
        self.emit(Mn::Call, &[Operand::Reg(RAX)])?;
        self.emit(Mn::Add, &[Operand::Reg(RSP), Operand::imm(args)]).map(|_| ())
    }
}

impl Emitter for X86 {
    fn pos(&self) -> usize {
        self.code.len()
    }

    fn note(&mut self, line: &str) {
        self.listing.push_str(line);
    }

    fn new_label(&mut self) -> usize {
        self.labels.push(None);
        self.labels.len() - 1
    }

    fn bind(&mut self, label: usize) {
        self.labels[label] = Some(self.code.len());
    }

    fn jump(&mut self, label: usize) -> R<()> {
        let at = self.code.len();
        let enc = self.emit(Mn::Jmp, &[Operand::Rel(5)])?;
        let field = enc.rel.ok_or("internal error: no rel field")?;
        self.label_refs.push((at + field.pos, at + enc.len, label));
        Ok(())
    }

    fn branch_zero(&mut self, label: usize) -> R<()> {
        self.emit(Mn::Test, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
        self.jcc(Cc::E, label)
    }

    fn branch_nonzero(&mut self, label: usize) -> R<()> {
        self.emit(Mn::Test, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
        self.jcc(Cc::Ne, label)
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

    fn take(&mut self) -> (Vec<u8>, String, Vec<Fixup>) {
        (std::mem::take(&mut self.code), std::mem::take(&mut self.listing), std::mem::take(&mut self.fixups))
    }

    fn asm_proc(&mut self, body: &str, label: &str, is_extern: &dyn Fn(&str) -> bool, sym_of: &dyn Fn(&str) -> R<Sym>) -> R<()> {
        let a = asm::assemble(body, label, Mode::Long64, 0, is_extern)?;
        let base = self.code.len();
        self.code.extend_from_slice(&a.bytes);
        for line in a.listing.lines() {
            self.listing.push_str(&format!("          {}\n", line));
        }
        for f in a.fixups {
            let sym = sym_of(&f.symbol)?;
            let kind = match f.kind {
                asm::FixupKind::Rel { end } => FixKind::Rel { end: base + end },
                asm::FixupKind::Abs => FixKind::Abs { size: f.size },
                asm::FixupKind::A64(_) => return Err("internal error: an AArch64 fixup in x86 code".to_string()),
            };
            self.fixups.push(Fixup { pos: base + f.pos, kind, sym, addend: f.addend });
        }
        Ok(())
    }

    fn entry_boot(&mut self, kmain: usize) -> R<()> {
        self.emit(Mn::Mov, &[Operand::Reg(RBX), Operand::Reg(RDI)])?;
        self.emit(Mn::Cld, &[])?;
        self.lea_sym(RDI, Sym::BssStart)?;
        self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::imm(0)])?;
        self.emit(Mn::Xor, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
        self.emit(Mn::RepStosq, &[])?;
        self.emit_rip(Mn::Lea, &[Operand::Reg(RSP), Operand::Mem(Mem::rip(0))], Sym::StackTop, 0)?;
        self.emit(Mn::Push, &[Operand::Reg(RBX)])?;
        self.call(kmain)?;
        let halt = self.new_label();
        self.bind(halt);
        self.emit(Mn::Hlt, &[])?;
        self.jump(halt)?;
        self.resolve_labels()
    }

    fn entry_host(&mut self, kmain: Option<usize>) -> R<()> {
        for r in [RBX, RBP, RDI, RSI, R12, R13, R14, R15] {
            self.emit(Mn::Push, &[Operand::Reg(r)])?;
        }
        self.emit(Mn::Cld, &[])?;
        match kmain {
            Some(entry) => {
                self.emit(Mn::Push, &[Operand::imm(0)])?;
                self.call(entry)?;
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
        Ok(())
    }

    /// The boot stub starts with `mov rbx, rdi; cld; lea rdi, [rip+x]` followed by `mov rcx, imm32` whose immediate is patched here.
    fn patch_entry(&self, blob: &mut [u8], bss_size: u64) -> R<()> {
        let qwords = bss_size.div_ceil(8) as i64;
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

    /// Emits the interrupt entry stub: uniform frame, call of the body, restore, iretq.
    fn stub(&mut self, idx: usize, vector: u8) -> R<()> {
        const HAS_ERROR_CODE: [u8; 10] = [8, 10, 11, 12, 13, 14, 17, 21, 29, 30];
        self.listing.push_str(&format!("-- handler stub for vector {}\n", vector));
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
        self.call(idx)?;
        self.emit(Mn::Add, &[Operand::Reg(RSP), Operand::imm(8)])?;
        for r in [R15, R14, R13, R12, R11, R10, R9, R8, RDI, RSI, RBP, RBX, RDX, RCX, RAX] {
            self.emit(Mn::Pop, &[Operand::Reg(r)])?;
        }
        self.emit(Mn::Add, &[Operand::Reg(RSP), Operand::imm(16)])?;
        self.emit(Mn::Iret, &[])?;
        Ok(())
    }

    fn prologue(&mut self, frame: i64) -> R<()> {
        self.emit(Mn::Push, &[Operand::Reg(RBP)])?;
        self.emit(Mn::Mov, &[Operand::Reg(RBP), Operand::Reg(RSP)])?;
        if frame > 0 {
            self.emit(Mn::Sub, &[Operand::Reg(RSP), Operand::imm(frame)])?;
        }
        Ok(())
    }

    fn epilogue(&mut self) -> R<()> {
        self.emit(Mn::Mov, &[Operand::Reg(RSP), Operand::Reg(RBP)])?;
        self.emit(Mn::Pop, &[Operand::Reg(RBP)])?;
        self.emit(Mn::Ret, &[])?;
        self.emit_trap_block()?;
        self.emit_index_blocks()
    }

    fn param_disp(&self, i: usize, count: usize) -> i64 {
        16 + 8 * (count - 1 - i) as i64
    }

    fn imm(&mut self, v: u64) -> R<()> {
        if v == 0 {
            self.emit(Mn::Xor, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
        } else {
            self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::imm(v as i64)])?;
        }
        Ok(())
    }

    fn addr_sym(&mut self, sym: Sym) -> R<()> {
        self.lea_sym(RAX, sym)
    }

    fn addr_frame(&mut self, disp: i64) -> R<()> {
        self.emit(Mn::Lea, &[Operand::Reg(RAX), Operand::Mem(Mem::at_disp(RBP, disp))]).map(|_| ())
    }

    fn load_frame(&mut self, disp: i64, ty: &Type) -> R<()> {
        self.load_mem(Mem::at_disp(RBP, disp), ty)
    }

    fn store_frame(&mut self, disp: i64) -> R<()> {
        self.emit(Mn::Mov, &[Operand::Mem(Mem::at_disp(RBP, disp)), Operand::Reg(RAX)]).map(|_| ())
    }

    fn zero_frame(&mut self, disp: i64, size: u64, word: bool) -> R<()> {
        if word {
            self.emit(Mn::Mov, &[Operand::Mem(Mem::at_disp(RBP, disp).sized(Width::B64)), Operand::imm(0)])?;
        } else {
            self.emit(Mn::Lea, &[Operand::Reg(RDI), Operand::Mem(Mem::at_disp(RBP, disp))])?;
            self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::imm(size as i64)])?;
            self.emit(Mn::Xor, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
            self.emit(Mn::RepStosb, &[])?;
        }
        Ok(())
    }

    fn push(&mut self) -> R<()> {
        self.emit(Mn::Push, &[Operand::Reg(RAX)]).map(|_| ())
    }

    fn pop_second(&mut self) -> R<()> {
        self.emit(Mn::Pop, &[Operand::Reg(RCX)]).map(|_| ())
    }

    fn pop_left(&mut self) -> R<()> {
        self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::Reg(RAX)])?;
        self.emit(Mn::Pop, &[Operand::Reg(RAX)]).map(|_| ())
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

    fn add_imm(&mut self, v: i64) -> R<()> {
        self.emit(Mn::Add, &[Operand::Reg(RAX), Operand::imm(v)]).map(|_| ())
    }

    fn scale(&mut self, size: u64) -> R<()> {
        self.emit(Mn::Imul, &[Operand::Reg(RAX), Operand::Reg(RAX), Operand::imm(size as i64)]).map(|_| ())
    }

    fn add_second(&mut self) -> R<()> {
        self.emit(Mn::Add, &[Operand::Reg(RAX), Operand::Reg(RCX)]).map(|_| ())
    }

    fn unary(&mut self, op: UnOp) -> R<()> {
        match op {
            UnOp::Neg => self.emit(Mn::Neg, &[Operand::Reg(RAX)])?,
            UnOp::BitNot => self.emit(Mn::Not, &[Operand::Reg(RAX)])?,
            UnOp::Not => self.emit(Mn::Xor, &[Operand::Reg(EAX), Operand::imm(1)])?,
        };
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
            Type::Int(IntKind::I8) => {
                self.emit(Mn::Movsx, &[Operand::Reg(RAX), Operand::Reg(AL)])?;
            }
            Type::Int(IntKind::I16) => {
                self.emit(Mn::Movsx, &[Operand::Reg(RAX), Operand::Reg(AX)])?;
            }
            _ => {}
        }
        Ok(())
    }

    fn binary(&mut self, op: BinOp, signed: bool) -> R<()> {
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
            }
            BinOp::And | BinOp::Or => return Err("internal error: a logical operator as a binary one".to_string()),
        }
        Ok(())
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
                    self.jump(done)?;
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
                    IntKind::I8 => (-128.0, 127.0, i8::MIN as i64 as u64, i8::MAX as u64),
                    IntKind::I16 => (-32768.0, 32767.0, i16::MIN as i64 as u64, i16::MAX as u64),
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
                    self.jump(end)?;
                    self.bind(small);
                }
                self.emit(Mn::Cvttsd2si, &[Operand::Reg(RAX), Operand::Xmm(0)])?;
                self.jump(end)?;
                self.bind(zero);
                self.imm(0)?;
                self.jump(end)?;
                self.bind(low);
                self.imm(lo_v)?;
                self.jump(end)?;
                self.bind(high);
                self.imm(hi_v)?;
                self.bind(end);
                self.normalize(to)
            }
            (None, None) => self.normalize(to),
        }
    }

    fn float_sqrt(&mut self, f: FloatKind) -> R<()> {
        self.to_xmm(f, 0, RAX)?;
        self.emit(if f == FloatKind::F64 { Mn::Sqrtsd } else { Mn::Sqrtss }, &[Operand::Xmm(0), Operand::Xmm(0)])?;
        self.from_xmm0(f)
    }

    /// The flags and the rounding mode live in MXCSR, read and written through a stack slot.
    fn float_env(&mut self, name: &str) -> R<()> {
        let slot = Operand::Mem(Mem::at(RSP));
        let slot32 = Operand::Mem(Mem::at(RSP).sized(Width::B32));
        match name {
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

    fn call(&mut self, proc_idx: usize) -> R<()> {
        let at = self.code.len();
        let enc = self.emit(Mn::Call, &[Operand::Rel(5)])?;
        let field = enc.rel.ok_or("internal error: no rel field")?;
        self.fixups.push(Fixup { pos: at + field.pos, kind: FixKind::Rel { end: at + enc.len }, sym: Sym::Proc(proc_idx), addend: 0 });
        Ok(())
    }

    fn call_value(&mut self) -> R<()> {
        self.emit(Mn::Call, &[Operand::Reg(RAX)]).map(|_| ())
    }

    fn drop_args(&mut self, n: usize) -> R<()> {
        self.emit(Mn::Add, &[Operand::Reg(RSP), Operand::imm(8 * n as i64)]).map(|_| ())
    }

    fn for_test(&mut self, counter: i64, limit: i64, signed: bool, end: usize) -> R<()> {
        self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at_disp(RBP, counter))])?;
        self.emit(Mn::Cmp, &[Operand::Reg(RAX), Operand::Mem(Mem::at_disp(RBP, limit))])?;
        self.jcc(if signed { Cc::Ge } else { Cc::Ae }, end)
    }

    fn for_step(&mut self, counter: i64) -> R<()> {
        self.emit(Mn::Inc, &[Operand::Mem(Mem::at_disp(RBP, counter).sized(Width::B64))]).map(|_| ())
    }

    /// `mov rax, [low]; cmp rax, [high]` and `jge`/`jae` to `end`, or `jg`/`ja` with `inclusive`; without it `dec qword [high]`.
    fn for_range_test(&mut self, low: i64, high: i64, signed: bool, inclusive: bool, end: usize) -> R<()> {
        self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at_disp(RBP, low))])?;
        self.emit(Mn::Cmp, &[Operand::Reg(RAX), Operand::Mem(Mem::at_disp(RBP, high))])?;
        let cc = match (signed, inclusive) {
            (true, false) => Cc::Ge,
            (true, true) => Cc::G,
            (false, false) => Cc::Ae,
            (false, true) => Cc::A,
        };
        self.jcc(cc, end)?;
        if !inclusive {
            self.emit(Mn::Dec, &[Operand::Mem(Mem::at_disp(RBP, high).sized(Width::B64))])?;
        }
        Ok(())
    }

    /// Up: `mov rax, [bound]; sub rax, [counter]`, down the other way round; `cmp rax, step; jb end` and `add` or `sub qword [counter], step`, through rcx when the step needs more than 31 bits.
    fn for_range_step(&mut self, counter: i64, bound: i64, step: u64, down: bool, end: usize) -> R<()> {
        let (from, minus) = if down { (counter, bound) } else { (bound, counter) };
        self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at_disp(RBP, from))])?;
        self.emit(Mn::Sub, &[Operand::Reg(RAX), Operand::Mem(Mem::at_disp(RBP, minus))])?;
        let by = if step <= 0x7FFF_FFFF {
            Operand::imm(step as i64)
        } else {
            self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::imm_full(step as i64)])?;
            Operand::Reg(RCX)
        };
        self.emit(Mn::Cmp, &[Operand::Reg(RAX), by])?;
        self.jcc(Cc::B, end)?;
        let mn = if down { Mn::Sub } else { Mn::Add };
        self.emit(mn, &[Operand::Mem(Mem::at_disp(RBP, counter).sized(Width::B64)), by]).map(|_| ())
    }

    /// `cmp rax, imm32` sign-extended, or through rcx, and `je`.
    fn case_eq(&mut self, v: u64, label: usize) -> R<()> {
        if fits_i32(v) {
            self.emit(Mn::Cmp, &[Operand::Reg(RAX), Operand::imm(v as i64)])?;
        } else {
            self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::imm_full(v as i64)])?;
            self.emit(Mn::Cmp, &[Operand::Reg(RAX), Operand::Reg(RCX)])?;
        }
        self.jcc(Cc::E, label)
    }

    /// `mov rcx, rax; sub rcx, lo; cmp rcx, width; jb`, with rdx for an immediate that needs more than 32 bits.
    fn case_range(&mut self, lo: u64, width: u64, label: usize) -> R<()> {
        self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::Reg(RAX)])?;
        if lo != 0 {
            if fits_i32(lo) {
                self.emit(Mn::Sub, &[Operand::Reg(RCX), Operand::imm(lo as i64)])?;
            } else {
                self.emit(Mn::Mov, &[Operand::Reg(RDX), Operand::imm_full(lo as i64)])?;
                self.emit(Mn::Sub, &[Operand::Reg(RCX), Operand::Reg(RDX)])?;
            }
        }
        if width <= 0x7FFF_FFFF {
            self.emit(Mn::Cmp, &[Operand::Reg(RCX), Operand::imm(width as i64)])?;
        } else {
            self.emit(Mn::Mov, &[Operand::Reg(RDX), Operand::imm_full(width as i64)])?;
            self.emit(Mn::Cmp, &[Operand::Reg(RCX), Operand::Reg(RDX)])?;
        }
        self.jcc(Cc::B, label)
    }

    fn branch_tag(&mut self, tag: i64, equal: bool, label: usize) -> R<()> {
        self.emit(Mn::Cmp, &[Operand::Mem(Mem::at(RAX).sized(Width::B64)), Operand::imm_full(tag)])?;
        self.jcc(if equal { Cc::E } else { Cc::Ne }, label)
    }

    fn is_tag(&mut self, tag: i64) -> R<()> {
        self.emit(Mn::Cmp, &[Operand::Mem(Mem::at(RAX).sized(Width::B64)), Operand::imm_full(tag)])?;
        self.emit(Mn::Setcc(Cc::E), &[Operand::Reg(AL)])?;
        self.emit(Mn::Movzx, &[Operand::Reg(EAX), Operand::Reg(AL)]).map(|_| ())
    }

    fn load_payload(&mut self) -> R<()> {
        self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at_disp(RAX, 8))]).map(|_| ())
    }

    fn store_payload(&mut self) -> R<()> {
        self.emit(Mn::Mov, &[Operand::Mem(Mem::at_disp(RCX, 8)), Operand::Reg(RAX)]).map(|_| ())
    }

    fn store_tag(&mut self, tag: i64) -> R<()> {
        self.emit(Mn::Mov, &[Operand::Mem(Mem::at(RCX).sized(Width::B64)), Operand::imm(tag)]).map(|_| ())
    }

    fn check_addr(&mut self, width: u64) -> R<()> {
        self.check_bounds(Operand::imm(width as i64))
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

    fn arena_used(&mut self, counter: usize) -> R<()> {
        self.lea_sym(RAX, Sym::Static(counter))?;
        self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at(RAX))]).map(|_| ())
    }

    fn arena_new(&mut self, counter: usize, elems: usize, count: u64, size: i64) -> R<()> {
        let full = self.new_label();
        let done = self.new_label();
        self.lea_sym(RCX, Sym::Static(counter))?;
        self.emit(Mn::Mov, &[Operand::Reg(RDX), Operand::imm(count as i64)])?;
        self.emit(Mn::Sub, &[Operand::Reg(RDX), Operand::Mem(Mem::at(RCX))])?;
        self.emit(Mn::Cmp, &[Operand::Reg(RAX), Operand::Reg(RDX)])?;
        self.jcc(Cc::A, full)?;
        self.emit(Mn::Mov, &[Operand::Reg(RDX), Operand::Mem(Mem::at(RCX))])?;
        self.emit(Mn::Add, &[Operand::Mem(Mem::at(RCX)), Operand::Reg(RAX)])?;
        self.emit(Mn::Imul, &[Operand::Reg(RCX), Operand::Reg(RAX), Operand::imm(size)])?;
        self.emit(Mn::Imul, &[Operand::Reg(RAX), Operand::Reg(RDX), Operand::imm(size)])?;
        self.lea_sym(RDI, Sym::Static(elems))?;
        self.emit(Mn::Add, &[Operand::Reg(RDI), Operand::Reg(RAX)])?;
        self.emit(Mn::Mov, &[Operand::Reg(RDX), Operand::Reg(RDI)])?;
        self.emit(Mn::Xor, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
        self.emit(Mn::RepStosb, &[])?;
        self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Reg(RDX)])?;
        self.jump(done)?;
        self.bind(full);
        self.emit(Mn::Xor, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
        self.bind(done);
        Ok(())
    }

    fn zero_static(&mut self, slot: usize, size: u64) -> R<()> {
        self.lea_sym(RDI, Sym::Static(slot))?;
        self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::imm(size as i64)])?;
        self.emit(Mn::Xor, &[Operand::Reg(EAX), Operand::Reg(EAX)])?;
        self.emit(Mn::RepStosb, &[]).map(|_| ())
    }

    fn zero_static_word(&mut self, slot: usize) -> R<()> {
        self.lea_sym(RAX, Sym::Static(slot))?;
        self.emit(Mn::Mov, &[Operand::Mem(Mem::at(RAX).sized(Width::B64)), Operand::imm(0)]).map(|_| ())
    }

    fn atomic_load(&mut self) -> R<()> {
        self.check_word()?;
        self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at(RAX))]).map(|_| ())
    }

    /// `lock cmpxchg` with the pointer and the expected value pushed and the new value in rax.
    fn atomic_cas(&mut self) -> R<()> {
        self.emit(Mn::Mov, &[Operand::Reg(RDX), Operand::Reg(RAX)])?;
        self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at_disp(RSP, 8))])?;
        self.check_word()?;
        self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::Reg(RAX)])?;
        self.emit(Mn::Pop, &[Operand::Reg(RAX)])?;
        self.emit(Mn::Add, &[Operand::Reg(RSP), Operand::imm(8)])?;
        self.emit(Mn::LockCmpxchg, &[Operand::Mem(Mem::at(RCX)), Operand::Reg(RDX)])?;
        self.emit(Mn::Setcc(Cc::E), &[Operand::Reg(AL)])?;
        self.emit(Mn::Movzx, &[Operand::Reg(EAX), Operand::Reg(AL)]).map(|_| ())
    }

    /// `lock xadd` for add and `xchg` for store and swap, with the pointer pushed and the value in rax.
    fn atomic_rmw(&mut self, name: &str) -> R<()> {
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

    fn cpu(&mut self, name: &str) -> R<()> {
        match name {
            "hlt" => self.emit(Mn::Hlt, &[]).map(|_| ()),
            "cli" => self.emit(Mn::Cli, &[]).map(|_| ()),
            "sti" => self.emit(Mn::Sti, &[]).map(|_| ()),
            "pause" => self.emit(Mn::Pause, &[]).map(|_| ()),
            "lgdt" | "lidt" | "invlpg" => {
                let mn = match name {
                    "lgdt" => Mn::Lgdt,
                    "lidt" => Mn::Lidt,
                    _ => Mn::Invlpg,
                };
                self.emit(mn, &[Operand::Mem(Mem::at(RAX))]).map(|_| ())
            }
            "cr3" => self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Cr(3)]).map(|_| ()),
            "cr2" => self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Cr(2)]).map(|_| ()),
            "set_cr3" => self.emit(Mn::Mov, &[Operand::Cr(3), Operand::Reg(RAX)]).map(|_| ()),
            "rdtsc" | "rdmsr" => {
                if name == "rdmsr" {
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
                self.emit(Mn::Mov, &[Operand::Reg(ECX), Operand::Reg(EAX)])?;
                self.emit(Mn::Pop, &[Operand::Reg(RAX)])?;
                self.emit(Mn::Mov, &[Operand::Reg(RDX), Operand::Reg(RAX)])?;
                self.emit(Mn::Shr, &[Operand::Reg(RDX), Operand::imm(32)])?;
                self.emit(Mn::Wrmsr, &[]).map(|_| ())
            }
            other => Err(format!("internal error: intrinsic {} not lowered", other)),
        }
    }

    /// `rep movsb` or `rep stosb` with the destination and the source or byte pushed and the count in rax.
    fn copy_set(&mut self, copy: bool) -> R<()> {
        if self.sandbox.is_some() {
            self.emit(Mn::Mov, &[Operand::Reg(RDX), Operand::Reg(RAX)])?;
            if copy {
                self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at(RSP))])?;
                self.check_bounds(Operand::Reg(RDX))?;
            }
            self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Mem(Mem::at_disp(RSP, 8))])?;
            self.check_bounds(Operand::Reg(RDX))?;
            self.emit(Mn::Mov, &[Operand::Reg(RAX), Operand::Reg(RDX)])?;
        }
        self.emit(Mn::Mov, &[Operand::Reg(RCX), Operand::Reg(RAX)])?;
        if copy {
            self.emit(Mn::Pop, &[Operand::Reg(RSI)])?;
            self.emit(Mn::Pop, &[Operand::Reg(RDI)])?;
            self.emit(Mn::RepMovsb, &[]).map(|_| ())
        } else {
            self.emit(Mn::Pop, &[Operand::Reg(RAX)])?;
            self.emit(Mn::Pop, &[Operand::Reg(RDI)])?;
            self.emit(Mn::RepStosb, &[]).map(|_| ())
        }
    }

    fn call_service(&mut self, slot: usize, args: usize) -> R<()> {
        self.call_slot(slot, 8 * args as i64)
    }
}

/// Whether a 64-bit pattern is an imm32 sign-extended.
fn fits_i32(v: u64) -> bool {
    (v as i64) >= i32::MIN as i64 && (v as i64) <= i32::MAX as i64
}
