# ADR 0122 – The x86 layer under kernel/arch/x86 and a root per target

Status: accepted (1.6.2)

## Context

After M85b (ADR 0121) the x86 files still lay among the portable ones:
descriptor tables, interrupt controllers, timers, PS/2, CMOS, ACPI, the
EFI runtime, fw_cfg and the reset. `kernel/main.tmxl` was the kernel's
root, `use`d them directly and called them in its boot sequence, and
portable files such as `pci.tmxl`, `keys.tmxl`, `input.tmxl` and
`parts.tmxl` reached them through `use`. A provider is checked with
every program that uses it, so every name in its files must resolve in
a host test too.

## Decision

- **The x86 files move under `kernel/arch/x86/`**, their host tests
  under `kernel/arch/x86/tests/`. M85c moves the PC layer in three steps:
  the files that are x86 as a whole first (1.6.2), then the cores and
  the gates out of `smp.tmxl` and `proc.tmxl`, then the x86 parts of
  paging, PCI's mapping and the drivers' port I/O.
- **A root file per target:** `tamxos.toml` names
  `kernel/arch/x86/root.tmxl`, which uses the portable `main.tmxl`, the
  provider `arch.tmxl` and `boot.tmxl`. An ARM root comes with M88.
- **The boot steps are names:** `kmain` stays portable in `main.tmxl` and
  calls `arch_boot_start`, `arch_boot_tables`, `arch_boot_firmware`,
  `arch_boot_runtime`, `arch_boot_interrupts`, `arch_boot_procs`,
  `arch_boot_pci`, `arch_boot_cores`, `arch_selftest` and `arch_sleep`.
  They live in `boot.tmxl`, outside the provider, since they reach the
  process table, PCI and the cores, which the provider would otherwise
  pull into every host test that uses it.
- **Portable callers get `arch_*` names** for what they took from the
  moved files: PS/2 (`arch_input_*`, `arch_kbd_*`, `arch_mouse_*`), MSI
  and legacy lines (`arch_msi_ok`, `arch_msi_address`, `arch_msi_data`,
  `arch_irq_line_on`), PCI's configuration ports (`arch_pci_cfg_read`,
  `arch_pci_cfg_write`), the firmware's boot entries
  (`arch_boot_entry_*`, `ARCH_BOOT_NONE`), the host's files
  (`arch_host_files`, `arch_host_file`) and the reset (`arch_reset`,
  `arch_power_off`). The x86 file that does the work defines the name;
  the stand-ins answer as a machine without that device.
- **`power.tmxl` stays portable:** the deadline, the sync and the
  reports; the reset and ACPI's S5 move to `kernel/arch/x86/reset.tmxl`.

## Consequences

- The x86 provider now uses the whole layer except `boot.tmxl`; a test
  with the stand-ins never reaches an x86 file that defines an `arch_*`
  name, since both would define it.
- `partgpt_test`, `virt_test` and `iommu_test` take the x86 provider:
  they test the EFI runtime and ACPI with the portable code.
- The order of the selftest lines changes: the x86 checks come first.
- `main.tmxl` still reaches the cores, the FPU and the hypervisor; it
  passes the aarch64 check after the later steps and M85d.
