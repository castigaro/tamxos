# ADR 0125 – The hypervisor under kernel/virt

Status: accepted (1.6.5)

## Context

After M85c the hypervisor still lay among the portable files under
`kernel/`: 25 files of VMX, EPT, the exits, the guests' devices, the
guests' memory, the IOMMU and the machine's virtualization features,
the record file `guest.tmxl`, and the shell commands `vm`, `virt` and
`iommu`. They hold most of the x86-only code that is left (asm, `cpu.*`,
`guest@`, `port@`, `handler`), so every portable file that reaches one
fails the aarch64 check, and the seed test of ADR 0124 has to leave them
out.

## Decision

- **One folder:** `kernel/virt/` takes `guest.tmxl`, `vmx.tmxl`,
  `ept.tmxl`, `vmexit.tmxl`, `vm.tmxl` and every other `vm*.tmxl`,
  `guestmem.tmxl`, `virt.tmxl` and `iommu.tmxl`, with the shell commands
  `shellvm.tmxl`, `shellvirt.tmxl` and `shelliommu.tmxl`;
  `kernel/virt/tests/` takes their 26 host tests. The files move unchanged
  but for their `use` paths.
- **What stays:** `net/vmtap.tmxl` is the network's side of a guest's
  card and holds no x86 code; `shellmachine.tmxl` is the shell's
  `machine` and only reads the hypervisor's answers.
- **Two steps:** this step moves; step 2 puts the hypervisor behind names
  that `kernel/arch/x86/kernel.tmxl` brings, with a file for "no
  hypervisor" for the stand-ins and later targets, and forbids portable
  files a `use` under `kernel/virt/`.

## Consequences

- `proc.tmxl`, `smp.tmxl`, `main.tmxl`, `shell.tmxl`,
  `shellmachine.tmxl` and `screenshare.tmxl` still `use` files under
  `kernel/virt/` until step 2.
- The seed test's `HYPERVISOR` list names the new paths.
