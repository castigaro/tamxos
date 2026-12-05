# ADR 0131 – The AArch64 emitter in the compiler in TamXL

Status: accepted (1.8.2)

## Context

M87b gave the seed an AArch64 emitter (ADR 0130). Both compilers emit
the same bytes for every target (ADR 0119), and TamXOs builds itself on
the Pi from M95 on, so the compiler in TamXL needs the same emitter and
the same checker rule for atomics. Its x86 emitter's procedures were the
interface of the lowering directly (ADR 0129).

## Decision

- **A switch per operation:** `kernel/tamxl/gen_emit.tmxl` holds the 56
  `ge_` procedures; each calls the x86 emitter (`gx_`, `gen_x86.tmxl`)
  or the AArch64 one (`ga_`, `gen_a64.tmxl`) by the static `gen_target`,
  which callers set like `gen_sandbox`. The switches are `in compile`,
  since the AArch64 side is.
- **The port:** `gen_a64.tmxl` follows `seed/src/lang/codegen/a64.rs`
  procedure by procedure over `a64_encode`, with register codes (0 to 30
  for x registers, `GA_SP`, `GA_XZR`, `GA_W` plus a number for w
  registers, `GA_S` plus a number for s registers) and helpers that fill
  `ga_ops` per operand shape. Label references keep the encoder's field
  kind where x86 keeps the instruction's end; the layout resolves the
  fixups `FIX_A64_BASE + kind` and `FIX_A64_LO12`.
- **The checker rule:** `check.tmxl` refuses an atomic on a `&place` off
  its 8-byte boundary for aarch64 with the seed's message, computed by
  `ck_word_offset` as the seed's `word_offset`.
- **Byte tests:** the snippets of `gen_test` move to
  `kernel/tamxl/tests/gen_snippets.tmxl`; `gen_a64_test` compiles the 46
  the seed takes for aarch64 and compares their bytes and layout with
  the seed's, which the seed's ignored test `dump_gen_snippets` writes
  for a scratch generator. It also checks the refusals of a boot entry
  and of a load address off a page.
- **Cross self-hosting:** the shell's `check --target aarch64 <file>`
  checks and generates the program's AArch64 code at `0x40200000` and
  prints `checked for aarch64: …, image H`, a hash of the blob's bytes
  and its bss and text sizes; `tamxlc check --target aarch64` prints the
  same line. An image larger than the build's 4 MiB kernel buffer (the
  NTFS tests embed their fixtures) is generated again into frames from
  `pmm`, twice as large up to 64 MiB, which are freed afterwards.
  `scripts/cross-selfhost-test.ps1` compares the line for every portable
  host test on `tamxos-next` with the seed's.

## Consequences

- TamXOs on x86 generates AArch64 code byte for byte as the seed does;
  M87 is reached. The kernel's ARM entry, vectors and loader with the
  cache upkeep for code written at run time come with M88.
- `gen_a64_test` runs on ARM in QEMU too (`arm-host-test`): the compiler
  in TamXL, compiled for aarch64 by the seed, gives the same bytes there.
- The kernel has 6319 procedures (from 6154), below the compiler's 8192.
