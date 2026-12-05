# ADR 0119 – ARM as the second target

Status: accepted (1.5.0)

## Context

The X of TamXOs stands for cross, but TamXOs runs only on x86-64: both
compilers emit x86 machine code straight from the checked syntax tree,
the kernel's processor layer and its boot path are x86 and PC, and
every driver finds its device through PCI. The user has a Raspberry Pi
400 (BCM2711, four Cortex-A72 cores, 4 GB) and wants TamXOs on it,
first without the hypervisor, without sound and without guests.

## Decision

- **Roadmap 8** ([roadmap8.md](../roadmap8.md)) brings TamXOs to the Pi
  400 in twelve milestones, M84 to M95: the target in the compilers,
  the kernel split into a portable part and an x86 part, an AArch64
  encoder, assembler and code generator, TamXOs on ARM in QEMU's `virt`
  machine, then the Pi itself (boot, SD card, PCIe and USB, Ethernet),
  and last the self-build on the Pi.
- **The target is part of every build.** A manifest names it with
  `[kernel] target` (`x86_64` by default, or `aarch64`), and `tamxlc
  check` takes `--target`. The checker refuses for aarch64 what only
  x86-64 has: `port@`, `guest@`, `asm proc` and `handler` (until the
  aarch64 assembler and vectors exist) and every `cpu` intrinsic but
  `hlt`, `cli`, `sti` and `pause`. Until its code generator exists, a
  build for aarch64 checks its kernel and stops.
- **Both compilers learn ARM in step.** The seed and the compiler in
  TamXL emit the same AArch64 bytes, as they do for x86, so programs that
  TamXOs compiles on the device run on the Pi and the Pi builds itself.
- **Linux's sources may be read, never copied,** for hardware a vendor
  documents nowhere else: the Pi's PCIe root complex, its VL805 USB
  controller and its GENET Ethernet. The design page of each such driver
  names what it learned from.
- **The development loop** runs the Pi from the development PC: the Pi
  boots over TFTP from a small server there, its SD card is its disk,
  and a script reads and drives its serial console through a USB-serial
  adapter. The Pi's firmware is an allowed runtime piece of its own ADR
  in M91.

## Consequences

- M84 adds the target to the manifest, the command line and both
  checkers without changing a byte of x86 code; `selfhost-test` and the
  code generator's byte tests stay as they are.
- The plan had M84 split the code generator into a lowering and one
  emitter per target. That split waits for M87, where the AArch64
  emitter exists to shape it; until then nothing would test it.
- A rule that atomics need 8-byte aligned fields, which AArch64's
  exclusive loads require, comes with M87 too, since records have no
  padding and only the code generator knows every address.
- Today `tamxlc check --target aarch64` fails on nearly every kernel
  file, since portable files reach x86 files (`domain.tmxl` writes an
  MSR). M85 splits them.
