# ADR 0028 – A modern platform

Status: accepted (M18)

## Context

Until M17 TamXOs ran on QEMU's i440fx machine and used what a PC of the
1990s offers:
- the 8259 PIC for interrupts and the 8254 PIT as its clock;
- PCI configuration through ports 0xCF8/0xCFC;
- a shared INTx line for the network card;
- at most 4 GiB of memory;
- a reset through port 0xCF9 or the keyboard controller.

A real PC of today has APICs, an HPET, PCIe with ECAM and MSI-X, memory
far above 4 GiB, and ACPI tables that describe it all. M19 (UEFI) and
M23 (a real PC) need them. On machines with UEFI only, the 8259 is often
present but unwired, and the PIT may be missing.

## Decision

- **The q35 machine.** QEMU's q35 machine, still booted by SeaBIOS,
  becomes the default (`TAMXOS_MACHINE`, `pc` goes back). Both disks
  stay on the root bus `pcie.0`, where they keep the legacy virtio
  interface.
- **ACPI tables without an interpreter.** `kernel/acpi.tmxl` reads the
  RSDP, the XSDT or RSDT, the MADT, the FADT, the MCFG and the HPET
  table, and checks every checksum. AML is not interpreted. Only the
  `_S5_` package is read from the DSDT by a byte pattern, for the power
  off.
- **The APICs instead of the PIC.** The 8259 is remapped and fully
  masked. ISA lines go through the I/O APIC, with the MADT's overrides
  (IRQ 0 → GSI 2 on QEMU), to the same vectors 32 + n as before. The
  local APIC takes every end of interrupt.
- **The APIC timer as the clock**, at 100 Hz like the PIT before it,
  calibrated against the HPET, or against PIT channel 2 when there is no
  HPET. `pit_ticks()`, `pit_sleep()` and `pit_watchdog` keep their names
  and count timer ticks whatever the source, so the many callers stay
  unchanged.
- **PCIe through ECAM** from the MCFG, with the extended configuration
  space, and **MSI-X** for the network card (vector 48), since the INTx
  routing of q35 is known only from AML (`_PRT`). Without MSI-X the
  card works without an interrupt, because the main loop wakes on every
  timer tick.
- **Memory above 4 GiB.** The frame allocator covers 64 GiB, and the
  identity map grows with the RAM above 4 GiB. Frames below 4 GiB are
  handed out first, so DMA buffers and 32-bit fields keep working.
- **Power through ACPI.** The reset register of the FADT comes first in
  the reset chain, and the new shell command `poweroff` writes `SLP_TYP`
  and `SLP_EN` to PM1a/PM1b.
- **Every piece falls back** when its table is missing: PIC and PIT
  without a MADT, ports without an MCFG, PIT calibration without an
  HPET, today's reset chain without a reset register. The same kernel
  boots on i440fx and on q35.

## Consequences

- TamXOs runs on the interrupt and timer hardware of current PCs and
  can use more than 4 GiB of memory; M19 and M23 build on it.
- Limits:
  - Without an AML interpreter, devices that only ACPI describes stay
    unknown. So does the INTx routing of PCI devices in APIC mode; a
    device without MSI or MSI-X gets no interrupt.
  - Only the first CPU runs; the MADT's other local APICs are counted,
    not started.
  - The identity map stops at 64 GiB, and RAM beyond it is ignored.
  - In the container, `poweroff` ends QEMU and Docker restarts it,
    exactly like `reboot`.
