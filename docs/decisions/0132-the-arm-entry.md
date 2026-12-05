# ADR 0132 – The ARM entry: loader, boot stub and device tree

Status: accepted (1.9.0)

## Context

M87 made both compilers emit AArch64 code, but the AArch64 emitter
refused a boot entry and a manifest for aarch64 built nothing. M88
boots TamXOs in QEMU's `virt` machine on one core. QEMU's `-kernel` and
the Pi's firmware both load an arm64 Linux Image and enter it with the
device tree's address in x0, at EL2 when the machine has it. TamXL code
needs the MMU on: with the MMU off, every data access is device memory,
where an unaligned access faults, and records have no padding.

## Decision

- **The loader `boot/a64.asm`** in the AArch64 dialect fills the image's
  first 8 KiB. It starts with the arm64 Image header: `text_offset` 0, so
  QEMU loads the image at RAM + 2 MiB, and `image_size`, which the image
  writer fills in with the kernel's bss and stack. The loader then:
  - stops when the tree lies inside the image's memory;
  - at EL2, sets `HCR_EL2.RW`, gives EL1 the counter and the timer, lets
    nothing trap and returns with `eret` to EL1h with every exception
    masked;
  - at EL1, turns on floating point without traps and loads a boot map of
    four 1 GiB blocks (device memory that never executes for the first,
    normal memory for three) through MAIR, TCR and TTBR0;
  - sets SCTLR's M, C, I and SA and clears A and WXN, then branches to
    the label `kernel` with x0 unchanged.
- **A manifest for aarch64** names `[image] out`, `loader` and `base`,
  and `[kernel] load_address`, which must be the loader's label `kernel`.
  Both compilers write the loader, zeros up to `kernel`, the kernel's blob
  and the size in `image_size`; the shell's `build` reports it as the
  seed does. `tamxos-arm.toml` builds `tamxos-arm.img` with the base at
  `0x40200000` and the kernel at `0x40202000`.
- **The AArch64 emitter's boot stub** follows the x86 one. It:
  - keeps x0 in x19;
  - zeroes bss and stack by a qword count that `patch_entry` puts into
    `movz` and `movk`;
  - sets `sp` to the stack top, pushes x19 and calls `kmain`;
  - ends in a `wfi` loop.
  Both compilers emit it, and `gen_a64_test` compares its bytes.
- **`kernel/fdt.tmxl`**, portable, reads a flattened device tree of
  version 17 in place:
  - paths with and without unit addresses, and the parents' cells for
    `reg`;
  - compatible strings, `stdout-path` by path or by alias, and the
    memory reservation block.
  `fdt_boot_info` makes a BootInfo (`BOOT_FIRMWARE_DT`): memory nodes
  give usable entries, the reservation block and the tree itself give
  reserved ones.
- **The ARM kernel** has its own root, `kernel/arch/a64/root.tmxl`:
  - its layer `arch.tmxl`: the PL011 that `stdout-path` names behind
    `arch_serial_*`, TPIDR_EL1 behind `arch_core_word`;
  - `boot.tmxl` with its own `kmain`, which opens the tree, finds the
    UART, makes the BootInfo, starts `pmm` and waits in `wfi`.
  `main.tmxl` joins with M88c.
- **Tests:**
  - `scripts/arm-boot-test.ps1` builds `tamxos-arm.toml` with the seed
    and boots it in QEMU at EL2 with 2 and 4 GiB and at EL1 with 1 GiB.
  - `selfhost-test` builds `tamxos-arm.toml` on TamXOs and compares the
    image byte for byte with the seed's.
  - `fdt_test` runs on both targets.

## Consequences

- TamXOs boots on ARM as far as the frame allocator. The boot map
  covers 4 GiB and `pmm` reserves the kernel from x86's `KERNEL_LOAD`.
  M88b brings the kernel's own page tables, which close both gaps; the
  Pi's map comes with M91.
- The ARM kernel runs at a fixed address. The Pi's firmware loads an
  image at another base, which M91 decides with a manifest of its own
  or with relocation.
- `VERSION` stays in `main.tmxl`, which the scripts read, so the ARM
  kernel greets without its version until M88c.
- No target is left without a code generator; the seed's message "no
  code generator for … yet" and the compiler in TamXL's
  `build_check_only` are gone.
