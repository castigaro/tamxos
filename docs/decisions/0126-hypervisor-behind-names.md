# ADR 0126 – The hypervisor behind names

Status: accepted (1.6.6)

## Context

After step 1 (ADR 0125) `main.tmxl`, `proc.tmxl`, `smp.tmxl`,
`shell.tmxl`, `shellmachine.tmxl` and `screenshare.tmxl` still used
files under `kernel/virt/`. Behind the first error of the aarch64 check
(`GdtPointer` in `vmx.tmxl`) more x86 names waited: `proc.tmxl` and
`smp.tmxl` read the FPU's area size and asm and the timer's
microseconds and rate, and `main.tmxl` calls the x86 boot steps.

## Decision

- **Names for the hypervisor:** portable files call `virt_boot`,
  `virt_poll`, `virt_core_run`, `virt_core_off`, `virt_guest_frames`,
  `virt_guest_entry`, `virt_guest_end`, `virt_guest_pending`,
  `virt_streams_close`, the services `virt_sys_guest_ask`, `_shm`,
  `_open`, `_read`, `_close` and `_find`, and the shell's
  `shell_cmd_vm`, `shell_cmd_virt`, `shell_cmd_iommu`,
  `shell_machine_virt`, `shell_put_screenshare`, `shell_vm_step`,
  `shell_vm_key`, `shell_vm_ask_step`, `shell_vm_ask_abort`,
  `shell_vm_stream_step`, `shell_in_console` and the record `VmAsk`.
- **Two providers:** `kernel/virt/hyp.tmxl` gives them on x86; it uses
  `kernel/arch/x86/kernel.tmxl`, `smp.tmxl`, `proc.tmxl`, `shell.tmxl`
  and the hypervisor's files, and `kernel.tmxl` uses it, so the root and
  every test that takes `kernel.tmxl` have the hypervisor.
  `kernel/virt/none.tmxl` gives them without one: no guest exists, the
  services answer "no guest" and "no stream", and the shell answers as on
  a PC without VT-x and IOMMU; a target without a hypervisor and the
  seed's check use it.
- **What moves into kernel/virt:** `core_run_guest` of `smp.tmxl` as
  `virt_core_run` into `hyp.tmxl`; the guest services of `proc.tmxl` as
  `virt_sys_guest_*` into `vmsys.tmxl`; `screenshare.tmxl` and its test;
  the lines of `machine` about VT-x and the IOMMU and the display line's
  part about a guest into `shellvirt.tmxl`, in the same words.
- **The x86 names left in portable files get arch_* names:**
  `arch_fpu_fresh`, `arch_fpu_load`, `arch_fpu_save`,
  `arch_core_fpu_load`, `arch_core_fpu_save`, `arch_fpu_reset`,
  `ARCH_FPU_BYTES`, `arch_us`, `arch_since` and `arch_cycles_per_ms`
  (instead of reading `timer_tsc_ms`); the stand-ins define them.
  `kernel/arch/test/boot.tmxl` stands in for the boot steps, beside the
  stand-ins as `boot.tmxl` stands beside the x86 provider.
- **The seed test is complete:** it fails when a portable file `use`s a
  file under `kernel/arch/` or `kernel/virt/`, and checks every portable
  file for aarch64 in one program with `kernel/arch/test/arch.tmxl`,
  `kernel/arch/test/boot.tmxl` and `kernel/virt/none.tmxl`; its lists
  `HYPERVISOR` and `FRAGMENTS` are gone.

## Consequences

- M85 is reached: the 152 portable files of `kernel/` check for aarch64
  together; `kernel/virt/` holds 35 files and 27 host tests.
- A program that takes `kernel.tmxl` compiles the shell too; `proc.tmxl`
  reached nearly the whole kernel before, so the cost is nil.
- The installer reads `machine` in the same words; `proc_test` and
  `shell_test` call the services by their `virt_sys_guest_*` names.
