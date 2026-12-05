# ADR 0128 – The AArch64 assembler dialect

Status: accepted (1.7.1)

## Context

M86a gave both compilers an AArch64 encoder (ADR 0127). The kernel's
ARM code of M88 (exception vectors, the switch from EL2, the context
switch) is written as `asm proc` bodies, which both checkers refused for
aarch64 since ADR 0119, because no assembler for it existed. The code
generator, which assembles x86 bodies, comes for aarch64 only with M87.

## Decision

- **One assembler, two dialects:** `seed/src/asm/` and
  `kernel/tamxl/asm.tmxl` keep their lexer, expressions, labels,
  directives and two passes and gain an AArch64 dialect
  (`asm::assemble_a64`, `asm_assemble_a64`, described in
  `docs/language/asm-a64.md`). `#` and `!` become punctuation; `bits` is
  refused in AArch64 source; every instruction is four bytes, so the
  first pass only counts.
- **Arm's syntax with `#` for immediates:** registers, `#expr`, shift and
  extend names with `#n`, the memory forms with writeback before (`!`)
  and after (`], #n`), labels or `#address` as targets. Bare numbers are
  refused, so an immediate is never mistaken for a target.
- **Names by position:** a name means a condition, a system register, a
  PState field, a barrier option or an operation only where the
  mnemonic takes one there; anywhere else it is an unknown operand. The
  shift and extend names and the register names are reserved.
- **External symbols** are allowed as targets and in `dq`; the assembler
  records a fixup with the encoder's field (`B26`, `B19`, `B14`, `Adr`,
  `Adrp`) for M87's layout. Low-12-bit relocations for `add` and loads
  wait for M87, where the code generator decides how code reaches
  statics.
- **The checkers assemble the bodies:** for aarch64 both checkers
  assemble every `asm proc` body right after collecting procedures and
  statics, with those names as external symbols, and report the first
  error at its line; the bytes are dropped. `handler` stays refused
  until M88.
- **QEMU's text goes back through the assembler:**
  `scripts/a64-decode-test.ps1` assembles QEMU's disassembly of every
  canonical word at its address and expects the word again.

## Consequences

- `asm proc` is allowed for aarch64; its calling convention is M87's.
- The x86 dialect is unchanged; its tests and the boot files give the
  same bytes, and `selfhost-test` compares the kernel as before.
- The kernel's compiler now carries the AArch64 encoder and assembler
  (6113 instead of 6007 procedures), so TamXOs checks ARM programs as
  the seed does.
