# ADR 0127 – An AArch64 encoder in both compilers

Status: accepted (1.7.0)

## Context

M86 brings both compilers an AArch64 encoder and assembler, so that M87's
code generator and M88's kernel code for ARM have bytes to emit. The x86
encoder takes a mnemonic and a list of operands in both compilers and is
checked against the Intel SDM by hand. No AArch64 decoder existed on the
development PC or the Docker host to check the new bytes against.

## Decision

- **The same model as x86:** `seed/src/a64/` and `kernel/tamxl/a64.tmxl`
  take a mnemonic and operands (registers, immediates, shifts, extends,
  memory operands with an offset, writeback or a register, PC-relative
  offsets, conditions, system registers, barrier options and the
  operations of `tlbi`, `dc`, `ic` and `at`) and give one 32-bit word.
- **What it encodes:** the base data-processing instructions with their
  aliases (`mov`, `cmp`, `neg`, `tst`, `mvn`, the shifts and extends),
  bitfields, multiply and divide, conditional select, loads and stores
  of every width with scaled, unscaled, pre-, post-index, register and
  literal addressing, pairs, the exclusive and acquire/release
  accesses of ARMv8.0 (the Cortex-A72 has no LSE atomics), branches,
  hints, barriers, exceptions, `mrs`, `msr` and the system operations,
  and scalar `f32` and `f64` arithmetic, comparison and conversion.
- **Forms as the usual assemblers choose them:** `mov` with an immediate
  takes `movz`, then `movn`, then `orr` with a bitmask; `add` takes the
  extended form beside `sp`; `ldr` falls back to `ldur` when the offset
  does not scale. The encoder rejects what the architecture calls
  unpredictable where it is cheap to see (writeback to the transferred
  register, `ldp` into one register twice).
- **PC-relative fields** are named (`B26`, `B19`, `B14`, `Adr`, `Adrp`)
  and `patch` rewrites them, for the assembler's symbols and the code
  generator's layout.
- **One list of vectors:** `seed/src/a64/tests.rs` holds the vectors,
  derived by hand from the encoding tables of the Arm Architecture
  Reference Manual; `kernel/tamxl/tests/a64_test.tmxl` holds the same
  395 vectors and rejected forms, written from the seed's list by a
  scratch tool, as are the name tables of `a64.tmxl`.
- **QEMU decodes the words:** by the user's decision the container
  carries `qemu-system-arm`; `scripts/a64-decode-test.ps1` loads the 260
  canonical words into a stopped `virt` machine and compares the
  disassembly of QEMU's monitor (Capstone) with the encoder's text. M87
  runs host tests in the same QEMU.
- **No text in TamXL:** as for x86, the compiler in TamXL ports the
  encoder and the name lookups, not the listing's text; its errors lead
  with the mnemonic.

## Consequences

- No byte of x86 code changes; `a64.tmxl` is a portable kernel file that
  nothing in the kernel uses yet, so the split test checks it for
  aarch64 and the kernel image stays as it was.
- M86b adds the assembler dialect (`docs/language/asm-a64.md`) on top
  and lets `asm proc` through for aarch64.
- A change to the encoder changes `tests.rs`, regenerates the TamXL
  vectors and runs `a64-decode-test`.
