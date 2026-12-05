# M87 – The AArch64 code generator (1.8.0 to 1.8.2)

The fourth round of [roadmap 8](../roadmap8.md): both compilers emit
AArch64 code. M87a splits the code generator into a lowering and an x86
emitter (ADR 0129), M87b brings the seed's AArch64 emitter and runs the
portable host tests in QEMU, M87c brings the emitter to the compiler in
TamXL (ADR 0131). M87 is reached with 1.8.2.

## M87a – A lowering and an x86 emitter (1.8.0)

### Files

| File | Holds |
| --- | --- |
| `seed/src/lang/codegen/mod.rs` | `generate`, `Output`, `EntryKind`, `Sym`, `Fixup`, the trait `Emitter`, the lowering `Gen` and the layout in `finish` |
| `seed/src/lang/codegen/x86.rs` | `X86`, the x86-64 emitter: the code, the listing, the fixups, the labels and their references, the sandbox's trap and the index sites' blocks |
| `kernel/tamxl/gen.tmxl` | the lowering, the labels, the trap label and the index sites (`gen_trap_label`, `gen_index_site`), the line table and the layout |
| `kernel/tamxl/gen_x86.tmxl` | the `ge_` procedures for x86-64 and its helpers `gx_` (`gx_emit`, `gx_op_*`, `gx_lea_rip`, `gx_jcc`, the checks' blocks, the floating-point moves) |

### The interface

The lowering drives a stack machine. The accumulator holds the current
value, the second register the right operand of a binary operator or
the address a store goes to; `push` saves the accumulator, `pop_second`
and `pop_left` take it back.

| Group | Operations (seed; TamXL with `ge_`) |
| --- | --- |
| labels | `new_label`, `bind` (shared in TamXL), `jump`, `branch_zero`, `branch_nonzero`, `resolve_labels` |
| procedures | `entry_boot`, `entry_host`, `patch_entry`, `stub`, `asm_proc`, `prologue`, `epilogue`, `param_disp` |
| values | `imm`, `addr_sym`, `addr_frame`, `load_frame`, `store_frame`, `zero_frame`, `push`, `pop_second`, `pop_left`, `load`, `store`, `add_imm`, `scale`, `add_second` |
| operators | `unary`, `normalize`, `binary`, `float_neg`, `float_binary`, `float_convert`, `float_sqrt`, `float_env` |
| calls | `call`, `call_value`, `drop_args`, `call_service` |
| statements | `for_test`, `for_step`, `branch_tag`, `is_tag`, `load_payload`, `store_payload`, `store_tag` |
| checks | `check_addr`, `check_index` |
| intrinsics | `arena_used`, `arena_new`, `zero_static`, `zero_static_word`, `atomic_load`, `atomic_cas`, `atomic_rmw`, `cpu`, `copy_set` |

- A fragment that one machine does in one instruction and another in
  several is one operation, so each emitter picks its own sequence:
  `for_step` is `inc qword [rbp + d]` on x86, a union's tag test
  `cmp qword [rax], tag` with a jump.
- The lowering keeps the order of evaluation: operands are evaluated
  left to right, pushed in that order, and each operation finds its
  inputs where the table above says; an emitter adds no evaluation of
  its own.
- `param_disp` belongs to the emitter, since the size of a pushed
  argument is the machine's; the locals' offsets are the lowering's.
- `epilogue` emits the return and then the blocks that failed checks
  jump to (the sandbox's trap, the index sites' calls through
  `sys_index`); `resolve_labels` follows it.

### What stayed

- Fixups name a symbol (`Sym`, `GSYM_*`) and a kind; the layout resolves
  them after the blobs, data and bss are placed. The kinds are x86's
  (`Rel` with the instruction's end, `Abs` with a size); M87b adds the
  AArch64 fields of ADR 0127.
- The listing is the seed's; the line table of the compiler in TamXL is
  written by the lowering before each statement.

### Tests

The split changes no byte. Before and after it the seed's
`build/tamxos.img`, `tamxos.efi`, `tamxos.lst` and `tamxos.map` and the
listings of every host test, program, course and series file under
`tamxlc check --listing`, with and without `--restricted`, were
identical (300 files). `gen_test` compares the compiler in TamXL with
the seed's bytes as before, every host test passes, and
`selfhost-test` builds the kernel on TamXOs byte for byte.

## M87b – The seed's AArch64 emitter (1.8.1)

### Files

| File | Holds |
| --- | --- |
| `seed/src/lang/codegen/a64.rs` | `A64`, the AArch64 emitter of the trait `Emitter` |
| `seed/src/lang/codegen/mod.rs` | `generate_for` with the target; the fixups `A64(kind)` and `A64Lo12` |
| `seed/src/qemu.rs` | the harness and `run`, which runs a program in QEMU's `virt` machine |
| `seed/src/lang/sema.rs` | `word_offset` and the rule for atomics on aarch64 |
| `seed/src/lang/a64_tests.rs` | the emitter's sequences and the resolved `adrp` and `add` |
| `scripts/arm-host-test.ps1` | every portable host test on aarch64, every course and series program on both targets |
| `kernel/proc.tmxl`, `kernel/smp.tmxl` | `Process` and `Core` with their narrow fields last |

### The machine

| Part | AArch64 |
| --- | --- |
| accumulator, second register | x0, x1; since M96b the top of the machine stays in x0, x1, d0 and d1 between operations ([m96-design.md](m96-design.md), ADR 0145) |
| scratch inside one operation | x2 to x7, x16, x17 |
| frame pointer, link register | x29, x30 |
| push, pop | `str x0, [sp, #-16]!`, `ldr x1, [sp], #16`; every slot 16 bytes |
| prologue | `stp x29, x30, [sp, #-16]!`, `mov x29, sp`, `sub sp, sp, #frame` |
| epilogue | `mov sp, x29`, `ldp x29, x30, [sp], #16`, `ret` |
| parameter `i` of `n` | `[x29 + 16 + 16 × (n - 1 - i)]` |
| call, value call, drop | `bl`, `blr x0`, `add sp, sp, #16 × n` |
| symbol address | `adrp x0, sym`, `add x0, x0, #lo12` |
| jump on zero | `cbz w0`, `cbnz w0` (the low 32 bits, as `test eax, eax`) |
| comparison | `cmp x0, x1`, `cset x0, cond` |
| union tag | `ldr x16, [x0]`, `cmp x16, #tag`, `b.eq` or `b.ne` |

- A frame slot within ±256 bytes of x29 is addressed directly, else
  through x16 (`sub x16, x29, #1, lsl #12`, `sub x16, x16, #0x390`); a
  frame above 4095 bytes takes two `sub`s, above 16 MiB x17.
- Constants: `mov` alone when `movz`, `movn` or a bitmask fits; else
  `movz` (or `movn` when more chunks are `0xFFFF` than zero) and `movk`
  for every other chunk.
- Loads by width: `ldrb`, `ldrh`, `ldr w`, `ldrsw` for `i32`, `ldr x`;
  `rev16` and `rev` turn `u16be` and `u32be`. Narrowing is `uxtb`,
  `uxth`, `mov w0, w0` and `sxtw`.
- Zeroing (`var` of a record or array, `arena.new`, `arena.reset`) and
  `mem.copy` and `mem.set` loop eight bytes at a time and then by byte.
- `cpu.hlt` is `wfi`, `cpu.cli` `msr daifset, #3`, `cpu.sti` `msr
  daifclr, #3`, `cpu.pause` `yield`.

### Floating point

- Values move with `fmov` between x0, x1 and d0, d1 (s0, s1 for `f32`);
  since M96b an `f64` stays in d0 or d1 between operations;
  `fadd`, `fsub`, `fmul`, `fdiv`, `fsqrt`, `fcvt` work on them.
- Comparisons are `fcmp` and `cset` with `eq`, `ne`, `mi`, `ls`, `gt` and
  `ge`; an unordered pair makes all but `!=` false, as on x86.
- `as` into an integer is `fcvtzu` or `fcvtzs` (truncating, saturating,
  NaN as 0) and for `u8`, `u16`, `u32` and `i32` a clamp with `csel`;
  from an integer it is `scvtf`, or `ucvtf` for `u64`.
- `float.flags` maps FPSR's IOC, IDC, DZC, OFC, UFC and IXC to MXCSR's
  bits 1, 2, 4, 8, 16, 32; `float.rounding` and `float.set_rounding`
  exchange FPCR's modes 1 (up) and 2 (down) with MXCSR's 1 (down) and 2
  (up); `float.clear_flags` clears FPSR's cumulative bits.

### Atomics and their alignment

| Call | AArch64 |
| --- | --- |
| `atomic.load` | `ldar x0, [x0]` |
| `atomic.store` | `stlr x1, [x0]`, `dmb ish` |
| `atomic.swap` | `ldxr x2, [x0]`, `stlxr w4, x1, [x0]`, `cbnz w4` back, `dmb ish` |
| `atomic.add` | `ldxr x2, [x0]`, `add x3, x2, x1`, `stlxr w4, x3, [x0]`, `cbnz w4` back, `dmb ish` |
| `atomic.cas` | `ldxr x3, [x0]`, `cmp x3, x1`, `b.ne` fail, `stlxr w4, x2, [x0]`, `cbnz w4` back, `dmb ish`; fail: `clrex`, `dmb ish` |

- `ldar`, `ldxr` and `stlxr` fault on a word off its 8-byte boundary,
  and records have no padding. A check for aarch64 computes the offset
  of the `&place` an atomic takes: names and pointer targets start on a
  boundary, fields add their offsets, constant indexes their element's,
  other indexes nothing when the element's size is a multiple of 8.
  Any other offset is "atomic.load needs an 8-byte aligned word on
  aarch64; this one lies at byte 1 of its record". A word behind a
  pointer to a misaligned record faults at run time.
- The rule found `Process` and `Core`: their `bool` and `u32` fields
  now follow the words.

### Running in QEMU

| Address | Holds |
| --- | --- |
| `0x40000000` | QEMU's device tree, 1 MiB |
| `0x40100000` | the harness, its vectors at `+0x800`, its level-1 table at `+0x1000` |
| `0x40200000` | the program, its bss, then an 8 MiB stack whose top is `sys_high` |
| `0x09000000` | the PL011 UART, device memory |

- QEMU starts `-M virt -cpu cortex-a72 -m 2048 -nodefaults` with both
  files through `-device loader` and the UART into a file; the harness
  runs at EL1.
- It sets CPACR_EL1 (FP and SIMD), MAIR_EL1 (device nGnRnE, normal
  write-back), TCR_EL1 (39-bit addresses, 4 KiB granule), TTBR0_EL1 and
  SCTLR_EL1 (M, C, SA, I; A and WXN off), then writes the slots
  `sys_services` and `sys_call` (a stub that answers 0), `sys_trap`,
  `sys_index`, `sys_low` and `sys_high`.
- It prints `R` and kmain's result, `T` for a failed sandbox check, `I`
  with the file, line, length and index of a failed index check, or `E`
  with ESR, ELR and FAR for an exception, all in hex, and ends with
  PSCI's SYSTEM_OFF (`hvc #0`). `tamxlc` turns the line into `result: N`
  or a fault: "fault: index 7 out of range 4 at idx.tmxl:5", "fault:
  division by zero in div+0x20".

### Tests

- `a64_tests.rs`: frames and calls, constants, big frames, `mmio@`
  barriers, atomics, division by zero, narrow and big-endian values, the
  resolved `adrp` and `add`, and the page rule; `sema_tests.rs`
  `aarch64_refuses_atomics_off_their_word`; `split_tests` generates the
  portable kernel for aarch64.
- `scripts/arm-host-test.ps1`: 106 portable host tests give `result: 0`
  in QEMU, 15 more reach x86-only code; 212 runs of course and series
  programs, with and without `--restricted`, give their x86 results.

## M87c – The emitter in the compiler in TamXL (1.8.2)

### Files

| File | Holds |
| --- | --- |
| `kernel/tamxl/gen_emit.tmxl` | the 56 `ge_` switches, which call `gx_` or `ga_` by `gen_target` |
| `kernel/tamxl/gen_a64.tmxl` | the port of `a64.rs`: the `ga_` operations and their helpers |
| `kernel/tamxl/gen_x86.tmxl` | the x86 emitter, its interface now `gx_` |
| `kernel/tamxl/gen.tmxl` | `gen_target`, the fixups `FIX_A64_BASE + kind` and `FIX_A64_LO12`, `gen_image_hash` |
| `kernel/tamxl/check.tmxl` | `ck_word_offset` and the rule for atomics on aarch64 |
| `kernel/tamxl/tests/gen_snippets.tmxl` | the snippets of the byte tests, shared by `gen_test` and `gen_a64_test` |
| `kernel/tamxl/tests/gen_a64_test.tmxl` | the seed's AArch64 bytes of 46 snippets and the refusals |
| `kernel/compiler.tmxl`, `kernel/shell.tmxl` | `compile_check_a64` and `check --target aarch64` |
| `scripts/cross-selfhost-test.ps1` | the images of every portable host test on TamXOs against the seed's |

### The port

- Register codes stand for operands: 0 to 30 are x registers, `GA_SP`
  (31) and `GA_XZR` (32) the stack pointer and the zero register,
  `GA_W` (64) plus a number a w register and `GA_WZR` the 32-bit zero
  register; `GA_S` (64) plus a number is an s register, a number alone a
  d register. Helpers such as `ga_rrr`, `ga_rri`, `ga_rm` and `ga_ff`
  fill `ga_ops` and call `a64_encode` at `g_pos`.
- A label reference keeps the word's position and the encoder's field
  kind in the arrays where x86 keeps the field and the instruction's end;
  `ga_resolve_labels` patches with `a64_patch`.
- `ga_frame` puts a frame slot's base and offset into `ga_mbase` and
  `ga_moff`, with x16 when the offset leaves ±256 bytes.
- The switches are `in compile`, since the AArch64 side is; the lowering's
  `gen_short_jump` follows.

### Tests

- `gen_a64_test`: the scratch generator reads the snippets of
  `gen_snippets.tmxl`, lets the seed's ignored test `dump_gen_snippets`
  generate them for aarch64 (bytes and the meta hash of bss, text,
  relocations and symbols) and writes `GA_*_HEX` and `GA_*_META`; seven
  snippets the seed refuses for aarch64 (ports, handlers, x86 asm, `cpu`
  intrinsics of x86 and the boot entry) are left out. All 46 matched
  on the first run; a changed register in `ga_pop_left` turns it red
  (3001), and so does a wrong meta hash (3007).
- `check_test` 5216 to 5220: the seed's cases of the alignment rule;
  without the rule 5216 fails.
- `check --target aarch64` prints `checked for aarch64: N procedures, M
  statics, text T bytes, K trust casts, image H`, as `tamxlc check
  --target aarch64` does; H is FNV over the blob's bytes, then bss and
  text size. An image larger than the build's 4 MiB kernel buffer is
  generated again into frames from `pmm` (owner `PMM_OWN_COMPILE`),
  twice as large up to 64 MiB; the NTFS tests need it, since they
  embed 3.8 MB of fixtures. `cross-selfhost-test` uploads the tree
  through `dev-test` and compares the line for every portable host
  test.
