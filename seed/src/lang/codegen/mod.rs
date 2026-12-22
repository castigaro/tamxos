//! Code generator: an accumulator-plus-stack lowering of the checked program onto one emitter per target (ADR 0129).

mod a64;
mod wasm;
mod x86;

use super::ast::*;
use super::sema::{ArenaOp, Checked, NameRef, SANDBOX_STATICS, StaticInit};
use super::types::*;
use crate::target::Target;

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
    /// An x86 rel32 field that ends at `end`.
    Rel { end: usize },
    Abs { size: usize },
    /// An AArch64 word's PC-relative field (ADR 0127); `adrp` takes the distance between the pages.
    A64(crate::a64::RelKind),
    /// The 12-bit immediate of an AArch64 `add` that completes an `adrp`: the low 12 bits of the target's address.
    A64Lo12,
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
    /// The offsets of the statics and of the blobs from the blob's start, by index.
    pub static_offsets: Vec<u64>,
    pub blob_offsets: Vec<u64>,
}

impl Output {
    /// A hash of the image: its blob's bytes, then its bss and text sizes, which the shell's `check --target aarch64` prints too (ADR 0130).
    pub fn image_hash(&self) -> u64 {
        let put = |h: u64, v: u64| (h ^ v).wrapping_mul(0x100000001B3);
        let h = self.blob.iter().fold(0xCBF29CE484222325u64, |h, b| put(h, *b as u64));
        put(put(h, self.bss_size), self.text_size as u64)
    }
}

/// The operations of the stack machine that the lowering drives. The accumulator holds the current value, the second register the right operand or the address a store goes to, and `push` and the pops move values through the machine stack.
trait Emitter {
    fn pos(&self) -> usize;
    /// Appends a line to the listing.
    fn note(&mut self, line: &str);
    fn new_label(&mut self) -> usize;
    fn bind(&mut self, label: usize);
    /// Binds a label of the lowering, which jumps reach with the machine in its plain shape: the accumulator in its register and nothing held back (ADR 0145).
    fn join(&mut self, label: usize) -> R<()> {
        self.bind(label);
        Ok(())
    }
    fn jump(&mut self, label: usize) -> R<()>;
    /// Jumps when the accumulator's low 32 bits are zero.
    fn branch_zero(&mut self, label: usize) -> R<()>;
    fn branch_nonzero(&mut self, label: usize) -> R<()>;
    /// Patches the jumps of the current procedure and forgets its labels.
    fn resolve_labels(&mut self) -> R<()>;
    /// Hands over the code, the listing and the fixups.
    fn take(&mut self) -> (Vec<u8>, String, Vec<Fixup>);

    /// Assembles an `asm proc` body in place, its external symbols resolved through `sym_of`.
    fn asm_proc(&mut self, body: &str, label: &str, is_extern: &dyn Fn(&str) -> bool, sym_of: &dyn Fn(&str) -> R<Sym>) -> R<()>;
    fn entry_boot(&mut self, kmain: usize) -> R<()>;
    fn entry_host(&mut self, kmain: Option<usize>) -> R<()>;
    /// Writes the size of bss into the boot entry stub.
    fn patch_entry(&self, blob: &mut [u8], bss_size: u64) -> R<()>;
    /// An interrupt entry stub that calls the handler procedure.
    fn stub(&mut self, idx: usize, vector: u8) -> R<()>;
    fn prologue(&mut self, frame: i64) -> R<()>;
    /// The return sequence and the blocks of the procedure's failed checks.
    fn epilogue(&mut self) -> R<()>;
    /// The frame offset of parameter `i` of `count`.
    fn param_disp(&self, i: usize, count: usize) -> i64;

    fn imm(&mut self, v: u64) -> R<()>;
    fn addr_sym(&mut self, sym: Sym) -> R<()>;
    fn addr_frame(&mut self, disp: i64) -> R<()>;
    fn load_frame(&mut self, disp: i64, ty: &Type) -> R<()>;
    fn store_frame(&mut self, disp: i64) -> R<()>;
    /// Zeroes a frame slot: one word, or `size` bytes.
    fn zero_frame(&mut self, disp: i64, size: u64, word: bool) -> R<()>;
    fn push(&mut self) -> R<()>;
    /// Pops into the second register.
    fn pop_second(&mut self) -> R<()>;
    /// Moves the accumulator into the second register and pops the left operand into the accumulator.
    fn pop_left(&mut self) -> R<()>;
    /// Loads from the address in the accumulator.
    fn load(&mut self, space: Space, ty: &Type) -> R<()>;
    /// Stores the accumulator to the address in the second register.
    fn store(&mut self, space: Space, ty: &Type) -> R<()>;
    fn add_imm(&mut self, v: i64) -> R<()>;
    fn scale(&mut self, size: u64) -> R<()>;
    fn add_second(&mut self) -> R<()>;
    fn unary(&mut self, op: UnOp) -> R<()>;
    /// Truncates the accumulator to a narrow integer type and extends it again.
    fn normalize(&mut self, ty: &Type) -> R<()>;
    /// An integer operator with the left operand in the accumulator and the right one in the second register; a comparison gives 0 or 1.
    fn binary(&mut self, op: BinOp, signed: bool) -> R<()>;
    fn float_neg(&mut self, f: FloatKind) -> R<()>;
    fn float_binary(&mut self, op: BinOp, f: FloatKind) -> R<()>;
    fn float_convert(&mut self, from: &Type, to: &Type) -> R<()>;
    fn float_sqrt(&mut self, f: FloatKind) -> R<()>;
    /// `float.flags`, `rounding`, `clear_flags` and `set_rounding`.
    fn float_env(&mut self, name: &str) -> R<()>;
    fn call(&mut self, proc_idx: usize) -> R<()>;
    /// Calls the procedure whose address is in the accumulator.
    fn call_value(&mut self) -> R<()>;
    fn drop_args(&mut self, n: usize) -> R<()>;
    /// Jumps to `end` unless the counter lies below the limit.
    fn for_test(&mut self, counter: i64, limit: i64, signed: bool, end: usize) -> R<()>;
    fn for_step(&mut self, counter: i64) -> R<()>;
    /// The entry of a `for` with `..=`, `by` or `reverse` (M106): jumps to `end` when the range from the word at `low` to the one at `high` is empty, `high` included with `inclusive`; without it the word at `high` goes down by one to the range's top.
    fn for_range_test(&mut self, low: i64, high: i64, signed: bool, inclusive: bool, end: usize) -> R<()>;
    /// The step of such a `for`: jumps to `end` when the distance from the counter to the bound, unsigned, lies below `step`, else moves the counter by `step`, down with `down`.
    fn for_range_step(&mut self, counter: i64, bound: i64, step: u64, down: bool, end: usize) -> R<()>;
    /// Jumps when the accumulator is `v` (M106).
    fn case_eq(&mut self, v: u64, label: usize) -> R<()>;
    /// Jumps when the accumulator minus `lo`, unsigned, lies below `width`.
    fn case_range(&mut self, lo: u64, width: u64, label: usize) -> R<()>;
    /// Compares the tag word at the accumulator's address and jumps when it is (or is not) `tag`.
    fn branch_tag(&mut self, tag: i64, equal: bool, label: usize) -> R<()>;
    fn is_tag(&mut self, tag: i64) -> R<()>;
    /// Loads the payload word of the union at the accumulator's address.
    fn load_payload(&mut self) -> R<()>;
    /// Stores the accumulator as the payload of the union at the second register's address.
    fn store_payload(&mut self) -> R<()>;
    fn store_tag(&mut self, tag: i64) -> R<()>;
    /// Sandbox: an access of `width` bytes at the accumulator's address.
    fn check_addr(&mut self, width: u64) -> R<()>;
    fn check_index(&mut self, n: u64, line: u32, blob: usize, end_ok: bool) -> R<()>;
    fn arena_used(&mut self, counter: usize) -> R<()>;
    /// Takes the accumulator's count of elements from an arena; 0 when it is full.
    fn arena_new(&mut self, counter: usize, elems: usize, count: u64, size: i64) -> R<()>;
    fn zero_static(&mut self, slot: usize, size: u64) -> R<()>;
    fn zero_static_word(&mut self, slot: usize) -> R<()>;
    fn atomic_load(&mut self) -> R<()>;
    fn atomic_cas(&mut self) -> R<()>;
    fn atomic_rmw(&mut self, name: &str) -> R<()>;
    /// The `cpu` intrinsics, after their arguments.
    fn cpu(&mut self, name: &str) -> R<()>;
    fn copy_set(&mut self, copy: bool) -> R<()>;
    /// Calls through a static slot with `args` arguments pushed.
    fn call_service(&mut self, slot: usize, args: usize) -> R<()>;
}

struct Gen<'a, E: Emitter> {
    c: &'a Checked,
    e: E,
    entry: EntryKind,
    proc_offsets: Vec<Option<usize>>,
    stub_offsets: Vec<Option<usize>>,
    local_offsets: Vec<i64>,
    param_count: usize,
    /// The enclosing loops: the label after the loop, the label `continue` jumps to, and the loop's name (M105).
    loops: Vec<(usize, usize, Option<String>)>,
    epilogue: usize,
}

/// Generates x86-64 code; with `sandbox`, every memory access through a place, `mem.copy` and `mem.set` is range-checked against `[sys_low, sys_high)`.
pub fn generate(c: &Checked, load_address: u64, stack_size: u64, entry: EntryKind, sandbox: bool) -> R<Output> {
    generate_for(c, Target::X86_64, load_address, stack_size, entry, sandbox)
}

/// Generates code for the target; AArch64 code expects its load address on a 4 KiB boundary, since `adrp` counts pages.
pub fn generate_for(c: &Checked, target: Target, load_address: u64, stack_size: u64, entry: EntryKind, sandbox: bool) -> R<Output> {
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
    match target {
        Target::X86_64 => lower(c, x86::X86::new(sandbox, index_slot), load_address, stack_size, entry),
        Target::Aarch64 => {
            if load_address & 0xFFF != 0 {
                return Err("an aarch64 image loads at a 4 KiB boundary".to_string());
            }
            lower(c, a64::A64::new(sandbox, index_slot), load_address, stack_size, entry)
        }
        Target::Wasm32 => Err("internal error: a wasm32 module comes from generate_wasm".to_string()),
    }
}

/// A WebAssembly module of a program (ADR 0158) and the layout of its memory, whose blob is the memory's image from address 0 on.
pub struct WasmOutput {
    pub module: Vec<u8>,
    pub layout: Output,
}

/// Generates a WebAssembly module with the host entry and a stack of `stack_size` bytes; with `sandbox`, every access through a place, `mem.copy` and `mem.set` is checked against the memory above the guard.
pub fn generate_wasm(c: &Checked, stack_size: u64, sandbox: bool) -> R<WasmOutput> {
    let slot = |name: &str| c.statics.iter().position(|s| s.name == name).ok_or(format!("internal error: no {}", name));
    let shared = std::rc::Rc::new(std::cell::RefCell::new(wasm::WasmIr::default()));
    let e = wasm::Wasm::new(shared.clone(), sandbox, slot("sys_services")?, slot("sys_call")?);
    let layout = lower(c, e, 0, stack_size, EntryKind::Host)?;
    let module = wasm::encode(c, &shared.borrow(), &layout, stack_size)?;
    Ok(WasmOutput { module, layout })
}

fn lower<E: Emitter>(c: &Checked, e: E, load_address: u64, stack_size: u64, entry: EntryKind) -> R<Output> {
    let mut g = Gen {
        c,
        e,
        entry,
        proc_offsets: vec![None; c.procs.len()],
        stub_offsets: vec![None; c.procs.len()],
        local_offsets: Vec::new(),
        param_count: 0,
        loops: Vec::new(),
        epilogue: 0,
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

impl<'a, E: Emitter> Gen<'a, E> {
    fn emit_entry(&mut self) -> R<()> {
        self.e.note("-- entry\n");
        match self.entry {
            EntryKind::Boot => {
                let entry = self.c.entry.ok_or("the kernel needs a kmain procedure")?;
                self.e.entry_boot(entry)
            }
            EntryKind::Host => self.e.entry_host(self.c.entry),
        }
    }

    fn gen_proc(&mut self, idx: usize) -> R<()> {
        let p = &self.c.procs[idx];
        if let Some(v) = p.vector {
            self.stub_offsets[idx] = Some(self.e.pos());
            self.e.stub(idx, v)?;
        }
        let p = &self.c.procs[idx];
        self.proc_offsets[idx] = Some(self.e.pos());
        self.e.note(&format!("-- proc {}\n", p.name));
        match &p.body {
            ProcBody::Asm(body) => {
                let c = self.c;
                let names: Vec<String> = c.procs.iter().map(|p| p.name.clone()).chain(c.statics.iter().map(|s| s.name.clone())).collect();
                let label = format!("{}:{} (asm proc {})", p.file, p.line, p.name);
                self.e.asm_proc(body, &label, &|s| names.iter().any(|n| n == s), &|s| symbol_by_name(c, s))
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
                self.e.prologue(frame)?;
                self.epilogue = self.e.new_label();
                self.loops.clear();
                self.gen_block(&stmts)?;
                let epilogue = self.epilogue;
                self.e.join(epilogue)?;
                self.e.epilogue()?;
                self.e.resolve_labels()
            }
        }
    }

    fn param_disp(&self, i: usize) -> i64 {
        self.e.param_disp(i, self.param_count)
    }

    fn local_disp(&self, i: usize) -> i64 {
        self.local_offsets[i]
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
                        self.e.store_frame(self.local_disp(slot))
                    }
                    None => {
                        let size = local_ty.size(&self.c.records, &self.c.unions);
                        self.e.zero_frame(self.local_disp(slot), size, local_ty.is_value())
                    }
                }
            }
            StmtKind::Assign { target, value, op: Some(op) } => self.gen_compound(target, value, *op),
            StmtKind::Assign { target, value, op: None } => {
                if let Some(Type::Union(u)) = self.c.types.get(&value.id) {
                    return self.gen_union_lit(target, value, *u);
                }
                // A store to a local writes the whole 64-bit slot, as bindings do.
                let local = matches!(target.kind, ExprKind::Name(_)) && matches!(self.c.names.get(&target.id), Some(NameRef::Local(_)));
                let ty = if local { Type::u64() } else { self.storage_type(target) };
                let space = self.space_of(target);
                self.gen_addr(target)?;
                if !matches!(target.kind, ExprKind::Name(_)) {
                    self.e.check_addr(ty.width())?;
                }
                self.e.push()?;
                self.gen_expr(value)?;
                self.e.pop_second()?;
                self.e.store(space, &ty)
            }
            StmtKind::If { arms, otherwise } => {
                let end = self.e.new_label();
                for (cond, body) in arms {
                    let next = self.e.new_label();
                    if let ExprKind::IsBind(subject, case, _) = &cond.kind {
                        self.gen_is_bind(cond, subject, case, next)?;
                    } else {
                        self.gen_expr(cond)?;
                        self.e.branch_zero(next)?;
                    }
                    self.gen_block(body)?;
                    self.e.jump(end)?;
                    self.e.join(next)?;
                }
                if let Some(b) = otherwise {
                    self.gen_block(b)?;
                }
                self.e.join(end)?;
                Ok(())
            }
            StmtKind::While { cond, body, label } => {
                let top = self.e.new_label();
                let end = self.e.new_label();
                self.e.join(top)?;
                self.gen_expr(cond)?;
                self.e.branch_zero(end)?;
                self.loops.push((end, top, label.clone()));
                self.gen_block(body)?;
                self.loops.pop();
                self.e.jump(top)?;
                self.e.join(end)?;
                Ok(())
            }
            StmtKind::Loop { body, label } => {
                let top = self.e.new_label();
                let end = self.e.new_label();
                self.e.join(top)?;
                self.loops.push((end, top, label.clone()));
                self.gen_block(body)?;
                self.loops.pop();
                self.e.jump(top)?;
                self.e.join(end)?;
                Ok(())
            }
            StmtKind::For { from, to, inclusive, step, reverse, body, label, .. } if *inclusive || step.is_some() || *reverse => {
                let (counter, limit) = self.c.for_slots[&s.id];
                let signed = self.local_type(counter).int_kind().map(|k| k.signed()).unwrap_or(false);
                let by = step.as_ref().map_or(1, |e| self.c.consts[&e.id]);
                let (cd, ld) = (self.local_disp(counter), self.local_disp(limit));
                // Upwards the counter starts at from and the limit holds the top; reverse the counter starts at the top and the limit holds from.
                let (low, high) = if *reverse { (ld, cd) } else { (cd, ld) };
                self.gen_expr(from)?;
                self.e.store_frame(low)?;
                self.gen_expr(to)?;
                self.e.store_frame(high)?;
                let top = self.e.new_label();
                let next = self.e.new_label();
                let end = self.e.new_label();
                self.e.for_range_test(low, high, signed, *inclusive, end)?;
                self.e.join(top)?;
                self.loops.push((end, next, label.clone()));
                self.gen_block(body)?;
                self.loops.pop();
                self.e.join(next)?;
                self.e.for_range_step(cd, ld, by, *reverse, end)?;
                self.e.jump(top)?;
                self.e.join(end)?;
                Ok(())
            }
            StmtKind::For { from, to, body, label, .. } => {
                let (counter, limit) = self.c.for_slots[&s.id];
                let signed = self.local_type(counter).int_kind().map(|k| k.signed()).unwrap_or(false);
                self.gen_expr(from)?;
                self.e.store_frame(self.local_disp(counter))?;
                self.gen_expr(to)?;
                self.e.store_frame(self.local_disp(limit))?;
                let top = self.e.new_label();
                let next = self.e.new_label();
                let end = self.e.new_label();
                self.e.join(top)?;
                self.e.for_test(self.local_disp(counter), self.local_disp(limit), signed, end)?;
                self.loops.push((end, next, label.clone()));
                self.gen_block(body)?;
                self.loops.pop();
                self.e.join(next)?;
                self.e.for_step(self.local_disp(counter))?;
                self.e.jump(top)?;
                self.e.join(end)?;
                Ok(())
            }
            StmtKind::Break(label) => {
                let (end, _) = self.loop_target(label).ok_or("internal error: break outside loop")?;
                self.e.jump(end)
            }
            StmtKind::Continue(label) => {
                let (_, next) = self.loop_target(label).ok_or("internal error: continue outside loop")?;
                self.e.jump(next)
            }
            StmtKind::Return(value) => {
                if let Some(v) = value {
                    self.gen_expr(v)?;
                }
                let epilogue = self.epilogue;
                self.e.jump(epilogue)
            }
            StmtKind::Expr(e) => self.gen_expr(e),
            StmtKind::Locked { take, give, body, .. } => {
                self.gen_expr(take)?;
                self.gen_block(body)?;
                self.gen_expr(give)
            }
            StmtKind::Match { subject, arms, otherwise } if !matches!(self.c.types[&subject.id], Type::Union(_) | Type::Ptr(..)) => {
                self.gen_value_match(s, subject, arms, otherwise.as_deref())
            }
            StmtKind::Match { subject, arms, otherwise } => {
                let hidden = self.local_disp(self.c.match_slots[&s.id]);
                let u = self.gen_union_subject(subject)?;
                self.e.store_frame(hidden)?;
                let end = self.e.new_label();
                for arm in arms {
                    let next = self.e.new_label();
                    self.e.load_frame(hidden, &Type::u64())?;
                    if let [item] = arm.items.as_slice() {
                        let tag = self.case_index(u, case_name(item))?;
                        self.e.branch_tag(tag, false, next)?;
                    } else {
                        let body = self.e.new_label();
                        for item in &arm.items {
                            let tag = self.case_index(u, case_name(item))?;
                            self.e.branch_tag(tag, true, body)?;
                        }
                        self.e.jump(next)?;
                        self.e.join(body)?;
                    }
                    if arm.bind.is_some() {
                        let bound = self.local_disp(self.c.arm_slots[&arm.id]);
                        self.e.load_payload()?;
                        self.e.store_frame(bound)?;
                    }
                    self.gen_block(&arm.body)?;
                    self.e.jump(end)?;
                    self.e.join(next)?;
                }
                if let Some(b) = otherwise {
                    self.gen_block(b)?;
                }
                self.e.join(end)?;
                Ok(())
            }
        }
    }

    /// `match` on an integer or a bool (M106): the subject once into its hidden slot, then per arm the subject, a jump into the body for each item and a jump to the next arm.
    fn gen_value_match(&mut self, s: &Stmt, subject: &Expr, arms: &[MatchArm], otherwise: Option<&[Stmt]>) -> R<()> {
        let hidden = self.local_disp(self.c.match_slots[&s.id]);
        self.gen_expr(subject)?;
        self.e.store_frame(hidden)?;
        let end = self.e.new_label();
        for arm in arms {
            let next = self.e.new_label();
            self.e.load_frame(hidden, &Type::u64())?;
            let body = self.e.new_label();
            for item in &arm.items {
                let lo = self.c.consts[&item.lo.id];
                match item.hi {
                    None => self.e.case_eq(lo, body)?,
                    Some(_) => match self.c.case_widths[&item.lo.id] {
                        0 => self.e.jump(body)?,
                        width => self.e.case_range(lo, width, body)?,
                    },
                }
            }
            self.e.jump(next)?;
            self.e.join(body)?;
            self.gen_block(&arm.body)?;
            self.e.jump(end)?;
            self.e.join(next)?;
        }
        if let Some(b) = otherwise {
            self.gen_block(b)?;
        }
        self.e.join(end)
    }

    /// The end and continue labels of the innermost loop, or of the enclosing loop of that name.
    fn loop_target(&self, label: &Option<String>) -> Option<(usize, usize)> {
        let found = match label {
            Some(name) => self.loops.iter().rev().find(|l| l.2.as_deref() == Some(name.as_str())),
            None => self.loops.last(),
        };
        found.map(|l| (l.0, l.1))
    }

    /// `target op= value` (M105): the place's address once, its value, the operand, the operator and its normalization, then the store; a local's store writes its whole slot as `<-` does.
    fn gen_compound(&mut self, target: &Expr, value: &Expr, op: BinOp) -> R<()> {
        let local = match (&target.kind, self.c.names.get(&target.id)) {
            (ExprKind::Name(_), Some(NameRef::Local(i))) => Some(*i),
            _ => None,
        };
        let ty = self.c.types[&target.id].clone();
        let place = self.storage_type(target);
        let space = self.space_of(target);
        self.gen_addr(target)?;
        if !matches!(target.kind, ExprKind::Name(_)) {
            self.e.check_addr(place.width())?;
        }
        self.e.push()?;
        match local {
            Some(i) => {
                let lt = self.local_type(i).plain().clone();
                self.e.load_frame(self.local_disp(i), &lt)?;
            }
            None => self.e.load(space, &place)?,
        }
        self.e.push()?;
        self.gen_expr(value)?;
        self.e.pop_left()?;
        if let Some(f) = ty.float_kind() {
            self.e.float_binary(op, f)?;
        } else {
            let signed = ty.int_kind().map(|k| k.signed()).unwrap_or(false);
            self.e.binary(op, signed)?;
            self.e.normalize(&ty)?;
        }
        self.e.pop_second()?;
        let store = if local.is_some() { Type::u64() } else { place };
        self.e.store(space, &store)
    }

    /// `if u is Case(x) then`: jumps to `next` unless the tag matches, else copies the payload word into the slot of `x`.
    fn gen_is_bind(&mut self, cond: &Expr, subject: &Expr, case: &str, next: usize) -> R<()> {
        let u = self.gen_union_subject(subject)?;
        let tag = self.case_index(u, case)?;
        self.e.branch_tag(tag, false, next)?;
        let bound = self.local_disp(self.c.is_slots[&cond.id]);
        self.e.load_payload()?;
        self.e.store_frame(bound)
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
            self.e.check_addr(self.c.unions[u].size)?;
        }
        self.e.push()?;
        if let Some(a) = payload {
            self.gen_expr(a)?;
            self.e.pop_second()?;
            self.e.store_payload()?;
        } else {
            self.e.pop_second()?;
        }
        self.e.store_tag(tag)
    }

    /// Puts the address of the union behind a `match` or `is` operand into the accumulator: a place's address or a pointer's value.
    fn gen_union_subject(&mut self, e: &Expr) -> R<usize> {
        match self.c.types[&e.id].clone() {
            Type::Union(u) => {
                self.gen_addr(e)?;
                if !matches!(e.kind, ExprKind::Name(_)) {
                    self.e.check_addr(self.c.unions[u].size)?;
                }
                Ok(u)
            }
            Type::Ptr(_, inner) => match *inner {
                Type::Union(u) => {
                    self.gen_expr(e)?;
                    self.e.check_addr(self.c.unions[u].size)?;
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

    /// Computes the address of an lvalue into the accumulator.
    fn gen_addr(&mut self, e: &Expr) -> R<()> {
        match &e.kind {
            ExprKind::Name(_) => match self.c.names[&e.id] {
                NameRef::Local(i) => self.e.addr_frame(self.local_disp(i))?,
                NameRef::Param(i) => self.e.addr_frame(self.param_disp(i))?,
                NameRef::Static(i) => self.e.addr_sym(Sym::Static(i))?,
                NameRef::Arena(a) => self.e.addr_sym(Sym::Static(self.c.arenas[a].elems))?,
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
                    self.e.add_imm(offset as i64)?;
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
                        self.e.add_imm(offset)?;
                    }
                } else {
                    self.e.push()?;
                    self.gen_expr(index)?;
                    if let (Type::Array(_, n), Some(&(blob, line, end_ok))) = (&bt, self.c.index_checks.get(&e.id)) {
                        self.e.check_index(*n, line, blob, end_ok)?;
                    }
                    if size != 1 {
                        self.e.scale(size)?;
                    }
                    self.e.pop_second()?;
                    self.e.add_second()?;
                }
            }
            ExprKind::Deref(p) => self.gen_expr(p)?,
            _ => return Err(format!("line {}: internal error: not a place", e.line)),
        }
        Ok(())
    }

    /// Evaluates an expression into the accumulator.
    fn gen_expr(&mut self, e: &Expr) -> R<()> {
        if let Some(v) = self.c.consts.get(&e.id) {
            return self.e.imm(*v);
        }
        let ty = self.c.types[&e.id].clone();
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Sizeof(_) => self.e.imm(0),
            ExprKind::Str(_) | ExprKind::Embed(_) => {
                let blob = self.c.blob_refs[&e.id];
                self.e.addr_sym(Sym::Blob(blob))
            }
            ExprKind::Name(_) => match self.c.names[&e.id] {
                NameRef::Local(i) => {
                    let lt = self.local_type(i).plain().clone();
                    self.e.load_frame(self.local_disp(i), &lt)
                }
                NameRef::Param(i) => self.e.load_frame(self.param_disp(i), &Type::u64()),
                NameRef::Static(i) => {
                    self.e.addr_sym(Sym::Static(i))?;
                    let st = self.c.statics[i].ty.clone();
                    self.e.load(Space::Mem, &st)
                }
                NameRef::Proc(i) => self.e.addr_sym(Sym::Proc(i)),
                NameRef::Const => match self.c.blob_refs.get(&e.id) {
                    Some(b) => self.e.addr_sym(Sym::Blob(*b)),
                    None => self.e.imm(0),
                },
                NameRef::Arena(_) => Err(format!("line {}: internal error: an arena used as a value", e.line)),
            },
            ExprKind::Field(..) | ExprKind::Index(..) | ExprKind::Deref(..) => {
                let space = self.space_of(e);
                let st = self.storage_type(e);
                self.gen_addr(e)?;
                self.e.check_addr(st.width())?;
                self.e.load(space, &st)
            }
            ExprKind::AddrOf(inner) => self.gen_addr(inner),
            ExprKind::Unary(op, inner) => {
                self.gen_expr(inner)?;
                if let (UnOp::Neg, Some(f)) = (op, ty.float_kind()) {
                    return self.e.float_neg(f);
                }
                self.e.unary(*op)?;
                self.e.normalize(&ty)
            }
            ExprKind::Binary(op, l, r) => self.gen_binary(*op, l, r, &ty),
            ExprKind::Cast(inner, _) => {
                self.gen_expr(inner)?;
                let from = self.c.types[&inner.id].clone();
                if from.is_float() || ty.is_float() {
                    return self.e.float_convert(&from, &ty);
                }
                self.e.normalize(&ty)
            }
            ExprKind::Trust(_, inner) => {
                self.gen_expr(inner)?;
                self.e.normalize(&ty)
            }
            ExprKind::Call(callee, args) => self.gen_call(e, callee, args),
            ExprKind::ArrayLit(_) => Err("internal error: array literal in expression".to_string()),
            ExprKind::Is(inner, case) => {
                let u = self.gen_union_subject(inner)?;
                let tag = self.case_index(u, case)?;
                self.e.is_tag(tag)
            }
            ExprKind::IsBind(..) => Err(format!("line {}: internal error: is with a binding outside a condition", e.line)),
        }
    }

    fn gen_binary(&mut self, op: BinOp, l: &Expr, r: &Expr, ty: &Type) -> R<()> {
        if op.is_logical() {
            let short = self.e.new_label();
            let end = self.e.new_label();
            let and = op == BinOp::And;
            self.gen_expr(l)?;
            if and { self.e.branch_zero(short)? } else { self.e.branch_nonzero(short)? }
            self.gen_expr(r)?;
            if and { self.e.branch_zero(short)? } else { self.e.branch_nonzero(short)? }
            self.e.imm(if and { 1 } else { 0 })?;
            self.e.jump(end)?;
            self.e.join(short)?;
            self.e.imm(if and { 0 } else { 1 })?;
            self.e.join(end)?;
            return Ok(());
        }
        let lt = self.c.types[&l.id].clone();
        let signed = lt.int_kind().map(|k| k.signed()).unwrap_or(false);
        self.gen_expr(l)?;
        self.e.push()?;
        self.gen_expr(r)?;
        self.e.pop_left()?;
        if let Some(f) = lt.float_kind() {
            return self.e.float_binary(op, f);
        }
        self.e.binary(op, signed)?;
        if matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge) {
            return Ok(());
        }
        self.e.normalize(ty)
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
            self.e.push()?;
        }
        match self.c.names.get(&callee.id) {
            Some(NameRef::Proc(i)) if matches!(callee.kind, ExprKind::Name(_)) => {
                self.e.call(*i)?;
            }
            _ => {
                self.gen_expr(callee)?;
                self.e.call_value()?;
            }
        }
        if !args.is_empty() {
            self.e.drop_args(args.len())?;
        }
        Ok(())
    }

    /// The `float.` intrinsics (ADR 0111).
    fn gen_float(&mut self, name: &str, args: &[Expr]) -> R<()> {
        match name {
            "sqrt" | "sqrt32" => {
                self.gen_expr(&args[0])?;
                self.e.float_sqrt(if name == "sqrt" { FloatKind::F64 } else { FloatKind::F32 })
            }
            "bits" | "bits32" | "from_bits" | "from_bits32" => self.gen_expr(&args[0]),
            "flags" | "rounding" | "clear_flags" => self.e.float_env(name),
            _ => {
                self.gen_expr(&args[0])?;
                self.e.float_env(name)
            }
        }
    }

    /// The `arena.` intrinsics (ADR 0020); they address the arena statics by name and need no sandbox checks.
    fn gen_arena(&mut self, op: ArenaOp, args: &[Expr]) -> R<()> {
        match op {
            ArenaOp::Used(a) => self.e.arena_used(self.c.arenas[a].counter),
            ArenaOp::New(a) => {
                let (counter, elems, count) = (self.c.arenas[a].counter, self.c.arenas[a].elems, self.c.arenas[a].count);
                let size = self.c.arenas[a].elem.size(&self.c.records, &self.c.unions) as i64;
                match args.get(1) {
                    Some(n) => self.gen_expr(n)?,
                    None => self.e.imm(1)?,
                }
                self.e.arena_new(counter, elems, count, size)
            }
            ArenaOp::Reset(l) => {
                let c = self.c;
                let life = &c.lifetimes[l];
                for &root in &life.roots {
                    self.e.zero_static(root, self.c.statics[root].size)?;
                }
                for &a in &life.arenas {
                    self.e.zero_static_word(self.c.arenas[a].counter)?;
                }
                Ok(())
            }
        }
    }

    /// The `atomic.` intrinsics (ADR 0066).
    fn gen_atomic(&mut self, name: &str, args: &[Expr]) -> R<()> {
        self.gen_expr(&args[0])?;
        if name == "load" {
            return self.e.atomic_load();
        }
        self.e.push()?;
        if name == "cas" {
            self.gen_expr(&args[1])?;
            self.e.push()?;
            self.gen_expr(&args[2])?;
            return self.e.atomic_cas();
        }
        self.gen_expr(&args[1])?;
        self.e.atomic_rmw(name)
    }

    fn gen_intrinsic(&mut self, name: &str, args: &[Expr]) -> R<()> {
        match name {
            "wrmsr" => {
                self.gen_expr(&args[1])?;
                self.e.push()?;
                self.gen_expr(&args[0])?;
                self.e.cpu(name)
            }
            "copy" | "set" => {
                self.gen_expr(&args[0])?;
                self.e.push()?;
                self.gen_expr(&args[1])?;
                self.e.push()?;
                self.gen_expr(&args[2])?;
                self.e.copy_set(name == "copy")
            }
            "write" => {
                self.gen_expr(&args[0])?;
                self.e.push()?;
                self.gen_expr(&args[1])?;
                self.e.push()?;
                let slot = self.c.statics.iter().position(|s| s.name == "sys_services").ok_or("internal error: no sys_services")?;
                self.e.call_service(slot, 2)
            }
            "call" => {
                // The four arguments go on the stack as for a call, and the call goes through the slot sys_call.
                for a in args.iter().take(4) {
                    self.gen_expr(a)?;
                    self.e.push()?;
                }
                let slot = self.c.statics.iter().position(|s| s.name == "sys_call").ok_or("internal error: no sys_call")?;
                self.e.call_service(slot, 4)
            }
            _ => {
                if let Some(a) = args.first() {
                    self.gen_expr(a)?;
                }
                self.e.cpu(name)
            }
        }
    }

    fn finish(mut self, load_address: u64, stack_size: u64) -> R<Output> {
        let (mut blob, listing, fixups) = self.e.take();
        let text_size = blob.len();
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
        for f in fixups.iter().chain(data_fixups.iter()) {
            let target = resolve(f.sym) as i64 + f.addend;
            match f.kind {
                FixKind::Rel { end } => {
                    let rel = target - end as i64;
                    blob[f.pos..f.pos + 4].copy_from_slice(&(rel as i32).to_le_bytes());
                }
                FixKind::A64(kind) => {
                    let pos = f.pos as i64;
                    let off = if kind == crate::a64::RelKind::Adrp { (target & !0xFFF) - (pos & !0xFFF) } else { target - pos };
                    let word = u32::from_le_bytes(blob[f.pos..f.pos + 4].try_into().unwrap());
                    let word = crate::a64::patch(word, kind, off).map_err(|e| format!("fixup at {:#x}: {}", f.pos, e))?;
                    blob[f.pos..f.pos + 4].copy_from_slice(&word.to_le_bytes());
                }
                FixKind::A64Lo12 => {
                    let word = u32::from_le_bytes(blob[f.pos..f.pos + 4].try_into().unwrap());
                    let word = word | ((target as u32 & 0xFFF) << 10);
                    blob[f.pos..f.pos + 4].copy_from_slice(&word.to_le_bytes());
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
            self.e.patch_entry(&mut blob, bss_size)?;
        }
        symbols.sort_by_key(|(_, v)| *v);
        let static_offsets = static_offsets.iter().map(|o| *o as u64).collect();
        let blob_offsets = blob_offsets.iter().map(|o| *o as u64).collect();
        Ok(Output { blob, bss_size, symbols, listing, abs_relocs, text_size, static_offsets, blob_offsets })
    }
}

fn symbol_by_name(c: &Checked, name: &str) -> R<Sym> {
    if let Some(i) = c.procs.iter().position(|p| p.name == name) {
        return Ok(Sym::Proc(i));
    }
    if let Some(i) = c.statics.iter().position(|s| s.name == name) {
        return Ok(Sym::Static(i));
    }
    Err(format!("unknown symbol '{}' in asm proc", name))
}

/// The case name of an item of a union `match`, which the checker proved a name.
fn case_name(item: &CaseItem) -> &str {
    match &item.lo.kind {
        ExprKind::Name(n) => n,
        _ => "",
    }
}
