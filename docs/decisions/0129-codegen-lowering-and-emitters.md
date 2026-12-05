# ADR 0129 – The code generator as a lowering and emitters

Status: accepted (1.8.0)

## Context

Both code generators walked the checked syntax tree and emitted x86
instructions in the same procedures: every statement and expression knew
`rax`, `rcx`, `push` and `rip`-relative addressing. M87 adds an AArch64
code generator (ADR 0119), which needs the same walk (frames, places,
unions, loops, arenas, checks, calls) with different instructions. A
copy of the walk per target would let the two drift apart.

## Decision

- **A lowering and one emitter per target:** the seed's code generator
  becomes `seed/src/lang/codegen/mod.rs` (the lowering, the program's
  layout and the fixups) and `seed/src/lang/codegen/x86.rs` (the x86-64
  emitter); the compiler in TamXL becomes `kernel/tamxl/gen.tmxl` and
  `kernel/tamxl/gen_x86.tmxl` with the same split.
- **The emitter's interface is a stack machine:** an accumulator, a
  second register, `push` and two pops, loads and stores per space and
  type, frame slots, symbol addresses, labels and jumps on zero, integer
  and floating-point operators, calls, and the fragments that differ too
  much between machines to share: the `for` test and step, union tags,
  sandbox and index checks, arenas, atomics, `cpu` intrinsics, `mem.copy`
  and `mem.set`, calls through a service slot, entry and interrupt stubs,
  prologue and epilogue. The seed's interface is the trait `Emitter`; in
  TamXL the `ge_` procedures are the interface and the `gx_` procedures
  x86's own helpers.
- **The lowering owns** the walk, the frame layout (locals at negative
  offsets of the frame pointer), labels of loops and the epilogue, the
  trap label and the index sites of a procedure, the symbol layout of
  text, blobs, data and bss, and the fixups' resolution. The emitter
  owns the bytes, its label references and the parameters' offsets.
- **The bytes stay the same:** the split changes no byte of x86 code.
  The seed's kernel image, loader, listing and map and the listings of
  every host test and program in normal and restricted mode are
  identical before and after; `gen_test` and `selfhost-test` compare the
  compiler in TamXL as before.

## Consequences

- M87b adds `seed/src/lang/codegen/a64.rs` beside `x86.rs`, M87c its
  port beside `gen_x86.tmxl`; in TamXL the `ge_` procedures then choose
  the emitter by the target.
- The compiler in TamXL has 41 procedures more (6154 instead of 6113).
