# ADR 0130 – The seed's AArch64 code generator

Status: accepted (1.8.1)

## Context

M87a split the code generator into a lowering and an x86 emitter
(ADR 0129). The AArch64 emitter follows the x86 one's accumulator and
stack (ADR 0119), but AArch64 has no push, its stack pointer must stay
on 16 bytes for many accesses, its constants and addresses take several
instructions, its atomics are exclusive loops that need aligned words,
and nothing on the development PC ran ARM code. The kernel's own ARM
entry, vectors and loader come with M88.

## Decision

- **Registers:** x0 is the accumulator and x1 the second register;
  x2 to x7 and x16, x17 are scratch inside one operation; x29 is the
  frame pointer, x30 the link register. Nothing lives in a register
  across a call, so a procedure keeps sp and x29 and may change
  everything else.
- **Stack and calls:** every push takes a 16-byte slot (`str x0, [sp,
  #-16]!`), so sp stays on 16 bytes and the harness runs with
  `SCTLR_EL1.SA` set. Arguments are pushed left to right, `bl` calls,
  the caller drops `16 × n` bytes; parameter `i` of `n` lies at
  `x29 + 16 + 16 × (n - 1 - i)`, the result is in x0. The prologue is
  `stp x29, x30, [sp, #-16]!; mov x29, sp; sub sp, sp, #frame`, the
  epilogue `mov sp, x29; ldp x29, x30, [sp], #16; ret`. An `asm proc`
  for aarch64 keeps this convention.
- **Constants and symbols:** a constant is one `movz`, `movn` or `orr`
  when one fits, else `movz` or `movn` with `movk` for every other
  16-bit chunk. A symbol's address is `adrp` and `add` with the low 12
  bits; the fixups `A64(Adrp)` and `A64Lo12` resolve them, so an AArch64
  image loads at a 4 KiB boundary. Calls and jumps use the encoder's
  fields `B26` and `B19`.
- **Memory:** frame slots within ±256 bytes are addressed from x29,
  others through x16. An `mmio@` load is followed by `dmb oshld`, an
  `mmio@` store preceded by `dmb oshst`; `port@` stays x86.
- **Integers:** a division or remainder by zero reaches `brk #0xD1`,
  as x86 raises its divide error; the other operators map one to one
  (`cset` after `cmp` for comparisons, `lslv` takes the count modulo 64
  as x86 does).
- **Floating point:** `fmov` moves values between x0, x1 and d0, d1 (or
  s0, s1). `scvtf` and `ucvtf` round once; `fcvtzs` and `fcvtzu`
  truncate, saturate and give 0 for NaN, and narrower kinds are clamped
  with `csel`, which gives x86's results. `float.flags` and
  `float.rounding` read FPSR and FPCR and give MXCSR's bit order and
  mode numbers.
- **Atomics:** `atomic.load` is `ldar`; `atomic.store` is `stlr` and
  `dmb ish`; swap, add and cas are `ldxr`/`stlxr` loops followed by `dmb
  ish`, so each orders like x86's locked instruction. A check for
  aarch64 refuses an atomic whose `&place` lies off an 8-byte boundary
  by the record offsets it can see ("atomic.add needs an 8-byte aligned
  word on aarch64; this one lies at byte 13 of its record"); a word
  reached through a misaligned pointer faults at run time.
- **Kernel records:** `Process` (`kernel/proc.tmxl`) and `Core`
  (`kernel/smp.tmxl`) move their `bool` and `u32` fields after the
  words, since records have no padding; every word of both is now on its
  boundary, and the asm offsets at the front of `Core` stay.
- **mem.copy and mem.set** move eight bytes at a time and the rest by
  byte, forward; only ranges that overlap with the destination less than
  eight bytes above the source differ from x86, which the manual calls
  unsafe already. `cpu.hlt` is `wfi`, `cpu.cli` and `cpu.sti` mask and
  unmask IRQ and FIQ (`msr daifset, #3`), `cpu.pause` is `yield`.
- **tamxlc run --target aarch64** generates the program for
  `0x40200000` and runs it in QEMU's `virt` machine (`seed/src/qemu.rs`;
  `TAMXLC_QEMU`, the path, or the Windows installer's folder). A harness
  at `0x40100000` turns on the FPU, an identity map (device memory below
  1 GiB, normal cacheable memory from 1 to 3 GiB) and the caches, fills
  the program's slots, calls kmain on a stack after its bss and prints
  the result on the UART; `sys_trap`, `sys_index` and every exception
  print what happened, and PSCI's SYSTEM_OFF ends QEMU. `tamxlc check
  --target aarch64` generates the code too.
- **ARM host tests:** `scripts/arm-host-test.ps1` runs every host test
  outside `kernel/arch/x86/` and `kernel/virt/` with `--target aarch64`
  (but `gen_test`, which runs the x86 code it generates) and every
  course and series program on both targets; `split_tests` generates
  the portable kernel for aarch64 in `cargo test`.

## Consequences

- 106 portable host tests give `result: 0` on aarch64 in QEMU; 15 reach
  x86-only code (they use the x86 provider) and wait for M88's. All 212
  runs of the course's and the series' programs give their x86 results.
- M87c brings the emitter and the alignment rule to the compiler in
  TamXL. The boot entry, interrupt stubs and the upkeep of the caches for
  code written at run time (`dc cvau`, `ic ivau`) come with M88's kernel.
