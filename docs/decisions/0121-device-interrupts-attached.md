# ADR 0121 – Device interrupts attach to the arch part

Status: accepted (1.6.1)

## Context

After M85a (ADR 0120) three portable drivers still declared their own
`handler` at a fixed x86 vector and sent the x86 EOI themselves:
`net/nic.tmxl` (MSI on 49), `net/virtio_net.tmxl` (INTx on 43, MSI-X on
48) and `usb/xhci.tmxl` (MSI or MSI-X on 50). A `handler` is x86-64
only (ADR 0119), and the EOI belongs to the interrupt controller, not to
the device.

## Decision

- **A driver attaches a procedure** with `arch_irq_attach(vector: u64,
  p: proc() in irq) -> bool` at boot and keeps no `handler`. The
  procedure does what the handler did for the device: wake the main
  loop, count, and for virtio's INTx read the ISR, which lowers the
  line.
- **The x86 part keeps the vectors** in `kernel/arch/x86/irqs.tmxl`: one
  `handler` per device vector calls what is attached there and sends the
  EOI, `intr_eoi(11)` for the INTx on 43 and `intr_eoi_vector()` for the
  MSI vectors. A vector nothing attached to counts in `irqs_unattached`.
- **`arch_irq_attach` runs in `boot`**, since it writes plain statics
  that the handlers read; the drivers attach from their boot entries
  (`nic_init`, `virtio_net_init`, `xhci_init`) before they turn the
  interrupt on, never from inside a domain.
- **No run-time table:** the four vectors are fixed statics. An attach
  to another vector answers false; the vectors stay the drivers'
  constants until an ARM interrupt controller needs others.

## Consequences

- Handlers remain only in x86 files (`exceptions`, `irq_defaults`,
  `lapic`, `pit`, `ps2`, `smp`, `arch/x86/irqs.tmxl`) and in the
  hypervisor's `vmpass.tmxl` (M85d).
- `irq.tmxl` times its wakes with `arch_cycles`, so it and
  `net/link.tmxl` pass `tamxlc check --target aarch64` with the
  stand-ins; the drivers still reach `pci.tmxl` and `paging.tmxl` until
  M85c.
- The IDT keeps the same vectors; only the procedures behind them moved.
