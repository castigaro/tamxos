# ADR 0098 – ACPI tables for the guest

Status: accepted (0.61.0)

## Context

A Linux guest booted without ACPI since M59a: the MP table named its
processor, `noapic` kept the 8259s, and PCI went through configuration
mechanism 1. NVIDIA's DRM modules, which would put the gpu guest's
console on the card's monitor, depend on `video`, which depends on
`wmi`, and both refuse to load while ACPI is off. M63 left the monitor
dark for that reason.

## Decision

- **Minimal tables, written by `vm start`.** One page at `0xE0000`,
  reserved in the e820 map and named in the zero page's
  `acpi_rsdp_addr`, holds an RSDP of revision 0, an RSDT, a FACS, a
  FADT of revision 1, an empty DSDT and a MADT. The MADT says what the
  MP table said (one processor with APIC id 0, the 8259s present, NMI
  on LINT1, no I/O APIC), since Linux ignores the MP table once ACPI
  runs.
- **ACPI without its interrupt routing.** The hypervisor appends
  `acpi=noirq` to every guest's command line unless the line names
  `acpi=` itself. Linux then scans PCI and routes interrupts as before,
  and the DSDT needs no PCI root bridge or `_PRT`.
- **A FADT with real PM1 blocks.** The FADT names SCI 9, no SMI command
  port (ACPI mode is on from the start), a PM1 event block at port
  `0x600` and a control block at `0x604`, no PM timer and no GPEs. The
  device model answers status 0, keeps the enable register so that what
  ACPICA enables reads back, and reads SCI_EN in the control block. A
  hardware-reduced FADT was rejected: Linux then drops the legacy PIC,
  which the guest's serial port and INTx lines need.

## Consequences

- `wmi`, `video` and NVIDIA's DRM modules can load in the gpu guest,
  so `nvidia_drm.fbdev=1` can put the guest's console on the monitor.
- The guest has no ACPI devices: no power button, no sleep states, no
  ACPI shutdown; `vm stop` ends a guest as before.
- Every guest, old image sets included, gets the tables, since the
  command line is extended by the hypervisor, not by the sets.
