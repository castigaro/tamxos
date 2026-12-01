# ADR 0002 – Code generation: accumulator plus stack, position independent

Status: accepted (M0)

## Context

The seed compiler emits x86-64 machine code directly, with no assembler,
linker or optimizer from outside. It must be small and bug-resistant; speed
of generated code does not matter before M3.

## Decision

- Every expression evaluates into `rax`; binary operators push the left value,
  evaluate the right one and pop into `rcx`.
- Locals live at `[rbp - disp32]`; globals, strings and calls are addressed
  RIP-relative or with `rel32` only, so the blob is position independent and
  needs no load-time relocation.
- One addressing mode (`[reg + disp32]`) and `rel32` jumps only.
- Own calling convention: arguments pushed left to right, result in `rax`,
  callee preserves `rbp` and `rsp` only, no SSE ever (for programs replaced
  by ADR 0111, which uses SSE2 inside single floating-point operations).
- Whole-program compilation into one byte vector (text, rodata, data, bss)
  with a fixup list resolved after emission; a symbol map and a listing are
  written next to the image.

## Consequences

- Generated code is three to five times slower than optimized code, which is
  irrelevant for M0–M2.
- Without an optimizer every load and store is effectively volatile, which is
  what MMIO code wants; the `mmio@` space keeps that guarantee once an
  optimizer exists.
- Interrupt entries and the long-mode trampoline are `asm proc` items that
  call ordinary procedures.
