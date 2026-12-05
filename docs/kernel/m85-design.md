# M85 – The kernel split, x86 only (1.6.0 to 1.6.6)

The second round of [roadmap 8](../roadmap8.md) splits the kernel into a
portable part and an x86 part, in four sub-rounds; nothing runs on ARM
yet. M85 is reached with 1.6.6. The decisions are ADR 0120 (M85a), ADR 0121 (M85b), ADR 0122, ADR 0123 and ADR 0124 (M85c), ADR 0125 and ADR 0126 (M85d).

| Sub-round | Subject | State |
| --- | --- | --- |
| M85a | The small services behind `arch_*` names | reached |
| M85b | Interrupts through `arch_irq_attach`, drivers without `handler` | reached |
| M85c | The processor layer under `kernel/arch/x86/`, a root file per target, a seed test over `use` lines | reached |
| M85d | The hypervisor under `kernel/virt/` | reached |

## M85a – The small services behind arch_* names

### Files

| File | Holds |
| --- | --- |
| `kernel/arch/x86/arch.tmxl` | the x86 provider: `use`s the five files below and nothing else |
| `kernel/arch/x86/uart.tmxl` | `com1`, `arch_serial_init`, `arch_serial_out` |
| `kernel/arch/x86/entropy.tmxl` | `entropy_cpuid_rdrand`, `entropy_rdrand` (both `asm`, `in rand`), `arch_entropy_has`, `arch_entropy`, `arch_cycles` |
| `kernel/arch/x86/gsbase.tmxl` | `gsbase_ready`, `gsbase_boot` (was `domain_boot`), `arch_core_word` |
| `kernel/arch/x86/pit.tmxl` | `arch_ticks` (was `pit_ticks`), `arch_tick_hz` (was `timer_rate`); the rest as before |
| `kernel/arch/x86/rtc.tmxl` | `arch_clock_read` (was `rtc_unix`) |
| `kernel/arch/test/arch.tmxl` | the stand-ins for host tests, `arch_test_ticks`, `arch_test_cycles` |
| `kernel/civil.tmxl` | `civil_days` (was `rtc_days`), for `clock.tmxl` and `rtc.tmxl` |
| `kernel/serial.tmxl`, `kernel/domain.tmxl`, `kernel/ssh/random.tmxl` | portable now: the formatting, the domains and the pool, over the names above |

The UART's file is not called `com1.tmxl`: Windows reserves `COM1` as a
device name, also with an extension, and refuses to copy the file.

### The names

| Name | Answers | x86 | Stand-in |
| --- | --- | --- | --- |
| `arch_serial_init()` | sets the diagnostic port up | COM1 at 0x3F8, 8N1 | nothing |
| `arch_serial_out(c: u8)` | sends one byte, waiting while the port is busy | COM1 | drops the byte |
| `arch_ticks() -> u64` | ticks since the timer started | `pit_tick_count` | `arch_test_ticks` |
| `arch_tick_hz() -> u64` | ticks per second, 0 before the timer starts | `timer_hz` (100) | 0 |
| `arch_clock_read() -> u64` | seconds since 1970 in UTC, 0 without a date | the CMOS clock | 0 |
| `arch_entropy_has() -> bool` (`in rand` on x86) | whether a hardware random source exists | CPUID bit for rdrand | false |
| `arch_entropy(out: @u64) -> bool` (`in rand` on x86) | one hardware random value, false when it keeps failing | rdrand, ten tries | false |
| `arch_cycles() -> u64` | a counter that runs on between two reads | rdtsc | a count of its reads |
| `arch_core_word() -> u64` | the running core's word, 0 on the first core and the host | the GS base | 0 |

- All are `in any` except the two entropy names on x86: an `asm`
  procedure is safe in a domain only inside it, and the random pool calls
  them in `rand`. The stand-ins touch only shared statics and stay `in
  any`, which `rand` code may call too.
- `domain_owner` answers 1 when `arch_core_word` is 0. `gsbase_boot`
  clears the first core's GS base at boot and lets `arch_core_word` read
  the MSR; before that, and on the host, it answers 0 without `rdmsr`.
- `clock_source` defaults to `arch_clock_read`; `fs_unix` and
  `fs_ticks` call the names directly.
- `net/net.tmxl` and `ssh/packet.tmxl` take `arch_cycles` where they read
  the time stamp counter.

### Providers

- Every program uses exactly one provider. `kernel/main.tmxl` uses
  `arch/x86/arch.tmxl`; two providers define every name twice, and a
  program without one fails on the first `arch_*` name, or on
  `clock_source`, whose initializer must name a procedure.
- Only a provider `use`s `pit.tmxl`, `rtc.tmxl` or a file under
  `kernel/arch/x86/`. x86 files that call further names of them
  (`timer_us`, `timer_since`, `timer_tsc_ms`, `timer_init`) rely on the
  provider of their program; since M85d portable files read the first
  three as `arch_us`, `arch_since` and `arch_cycles_per_ms`.
- Of the 153 host tests 93 use the stand-ins, 30 the x86 provider (those
  that reach `proc.tmxl`, `smp.tmxl`, the hypervisor, `pit.tmxl`'s other
  names or rdrand), and 30 reach no `arch_*` name. `random_test` takes
  the x86 provider on purpose, to test rdrand.
- `tamxlc check` of a lone portable file needs a provider as a second
  root: `tamxlc check kernel/fs.tmxl kernel/arch/test/arch.tmxl`, or the
  x86 provider for the kernel's view.
- The VS Code extension adds `arch/x86/arch.tmxl` from the nearest folder
  above that has one when a file's uses reach no provider, for the
  diagnostics and for lookups (`Index.provider`).
- The lesson 12 solutions of the course use the x86 provider beside
  `kernel/shell.tmxl`.

### Checked for aarch64

With the stand-ins `serial.tmxl`, `klog.tmxl`, `domain.tmxl`,
`ssh/random.tmxl`, `civil.tmxl`, `blk.tmxl` and `fs.tmxl` pass `tamxlc
check --target aarch64`. `clock.tmxl` still reaches `fwcfg.tmxl` through
`keys.tmxl` (M85c), the network the `handler` of `net/nic.tmxl` (M85b).

### Tests

- Every host test with its provider ends with `result: 0`; `random_test`
  calls `arch_entropy_has` and `arch_entropy` through `rand`.
- `front_test` counts ten `use` lines in `kernel/ssh/ssh.tmxl`, which no
  longer uses `pit.tmxl`.
- `editors/vscode/test/features.test.js`: the provider found for a
  portable file and for an x86 file, none for the kernel root, a test
  with stand-ins and `lib/`, and `arch_ticks` looked up in `pit.tmxl` or
  in the stand-ins.
- `desk-load-test` runs `desktop-test -NoStart`: its fingers step (M83)
  starts a program, which a build on a core refuses (M53), so it passed
  only when the start fell between two builds.
- Tier 3 on `tamxos-next`, once under SeaBIOS, and `selfhost-test`: the
  image built on TamXOs equals the seed's byte for byte.

## M85b – Device interrupts attached (1.6.1)

The decision is ADR 0121.

### Files

| File | Holds |
| --- | --- |
| `kernel/arch/x86/irqs.tmxl` | `arch_irq_attach`, `irqs_43`, `irqs_48`, `irqs_49`, `irqs_50`, `irqs_none`, `irqs_unattached` and the handlers at 43, 48, 49 and 50 |
| `kernel/arch/test/arch.tmxl` | `arch_irq_attach`, which answers true and keeps nothing |
| `kernel/net/nic.tmxl` | `nic_irq` (was `handler nic_msi_irq at 49`) |
| `kernel/net/virtio_net.tmxl` | `virtio_irq_intx` (was `handler virtio_irq at 43`), `virtio_irq_msix` (was `handler virtio_msix at 48`) |
| `kernel/usb/xhci.tmxl` | `xhci_irq` (was `handler xhci_msi_irq at 50`) |
| `kernel/irq.tmxl` | the wakes timed with `arch_cycles` instead of `rdtsc` |

### How an interrupt runs

- `arch_irq_attach(vector, p) -> bool` is `in boot` and sets the static of
  the vector; the drivers call it from `nic_init`, `virtio_net_init` and
  `xhci_init` before they turn MSI, MSI-X or the INTx on. A vector other
  than 43, 48, 49 or 50 answers false, and `nic_init` then leaves MSI
  off.
- The handler of the vector calls the attached procedure and sends the
  EOI: `intr_eoi(11)` for 43, the INTx of virtio-net on ISA line 11,
  `intr_eoi_vector()` for the MSI vectors. Before an attach it counts
  in `irqs_unattached`.
- The attached procedures are `in irq` and do what the handlers did:
  `net_irq` or `irq_wake`, the driver's count, and for virtio's INTx the
  read of the ISR, which lowers the line.

### Checked for aarch64

With the stand-ins `irq.tmxl` and `net/link.tmxl` pass too. The card
drivers and `usb/xhci.tmxl` reach `paging.tmxl` through `pci.tmxl`
(M85c).

### Tests

- Every host test, unchanged: none called a handler.
- Tier 3 on `tamxos-next`, once under SeaBIOS, and `selfhost-test`.

## M85c, step 1 – The x86 layer and the root (1.6.2)

The decision is ADR 0122. Steps 2 (the cores and the gates) and 3
(paging, PCI's mapping, port I/O, the test over `use` lines) follow.

### Files

| File | Holds |
| --- | --- |
| `kernel/arch/x86/root.tmxl` | the kernel's root: `main.tmxl`, `arch.tmxl`, `boot.tmxl`; `tamxos.toml` names it |
| `kernel/arch/x86/boot.tmxl` | the x86 steps of `kmain`, `arch_selftest`, `arch_sleep` (was `kernel_sleep`), `nx_selftest` |
| `kernel/arch/x86/arch.tmxl` | the provider, now the whole layer but `boot.tmxl` |
| `kernel/arch/x86/gdt.tmxl`, `idt.tmxl`, `tss.tmxl`, `exceptions.tmxl`, `irq_defaults.tmxl`, `pic.tmxl`, `lapic.tmxl`, `ioapic.tmxl`, `intr.tmxl`, `hpet.tmxl`, `pit.tmxl`, `rtc.tmxl`, `fpu.tmxl`, `ps2.tmxl`, `acpi.tmxl`, `efirt.tmxl`, `fwcfg.tmxl` | moved from `kernel/` unchanged but for the names below |
| `kernel/arch/x86/reset.tmxl` | `arch_reset` (was `power_reset`), `arch_power_off` (was `power_off`), the ports and `reset_fallback` |
| `kernel/arch/x86/pcicfg.tmxl` | the ports 0xCF8 and 0xCFC, `pci_address`, `arch_pci_cfg_read`, `arch_pci_cfg_write` |
| `kernel/power.tmxl` | the deadline, the sync and the reports; `power_reset_hook` and `power_off_hook` default to the two names above |
| `kernel/arch/x86/tests/` | `acpi_test`, `fwcfg_test`, `hpet_test`, `idt_test`, `intr_test` (moved), `reset_test` (the S5 steps of `power_test`), `pcicfg_test` |

### The names

| Name | x86 | Stand-in |
| --- | --- | --- |
| `arch_input_init() -> bool` (`in boot`) | `ps2_init` before | false |
| `arch_input_present()`, `arch_kbd_present()` | a PS/2 controller, a PS/2 keyboard | false |
| `arch_kbd_byte(out)`, `arch_mouse_byte(out)` | the PS/2 rings | false |
| `arch_mouse_wheel()` | the IntelliMouse wheel | false |
| `arch_input_kicked()`, `arch_input_unkick()` | `ps2_kick` | false, nothing |
| `arch_input_wake(p)` (`in boot`) | sets `ps2_irq_wake` | nothing |
| `arch_msi_ok()` | APIC mode | `arch_test_msi` |
| `arch_msi_address()`, `arch_msi_data(v)` | the local APIC's message | 0, the vector |
| `arch_irq_line_on(line, vector) -> bool` | unmasks the ISA line in PIC mode when it arrives at vector | false |
| `arch_pci_cfg_read`, `arch_pci_cfg_write` | the ports, when there is no ECAM window | all ones, nothing |
| `arch_boot_entry_ready`, `_add`, `_next`, `_list`, `_text`, `ARCH_BOOT_NONE` | UEFI's Boot#### variables (were `efirt_ready`, `efirt_boot_add` and so on) | none |
| `arch_host_files()`, `arch_host_file(name, buf, cap, size)` | QEMU's fw_cfg | false |
| `arch_reset()`, `arch_power_off()` | `reset.tmxl` | nothing |

### The boot sequence

`kmain` keeps its order and calls the x86 steps by name:
`arch_boot_start` (the GS base; since M89a it also turns the value
the loader handed over into the BootInfo, ADR 0135), `arch_boot_tables` (the EFI system
table, GDT and IDT), `arch_boot_firmware` (ACPI, before page 0 is
unmapped), `arch_boot_runtime` (the UEFI runtime services, after the
hardening), `arch_boot_interrupts` (APICs or PIC, the timer, `sti`),
`arch_boot_procs` (the fault recovery and the watchdog, after
`proc_init`), `arch_boot_pci` (ECAM from the MCFG), `arch_input_init`,
`arch_boot_cores` (TSS, SSE, `smp_init`), `arch_input_wake` and, in
the main loop, `arch_sleep`. `selftest_run` calls `arch_selftest`
first, so `idt`, `acpi`, `breakpoint`, `pic`, `apic`, `hpet`, `pit` and
`nx` come before `smp`.

### Tests

- Every host test; `power_test` with the stand-ins, `partgpt_test`,
  `virt_test` and `iommu_test` with the x86 provider; `msix_test` turns
  MSI on through `arch_test_msi`.
- `manifest_test` reads the root from `tamxos.toml`; the VS Code
  extension checks `main.tmxl` with the root (`features.test.js`).
- Tier 3 on `tamxos-next`, once under SeaBIOS, and `selfhost-test`.

## M85c, step 2 – The cores and the switch (1.6.3)

The decision is ADR 0123. Step 3 (paging, PCI's mapping, port I/O, the
test over `use` lines) follows.

### Files

| File | Holds |
| --- | --- |
| `kernel/arch/x86/ctx.tmxl` | `ProcCtx` (from `proc.tmxl`), `IrqFrame` (from `irq.tmxl`), the selectors (`ctx_cs`, `ctx_ss`, `ctx_selectors`, was `proc_selectors`), the `arch_ctx_*` and `arch_frame_*` names; part of the provider |
| `kernel/arch/x86/mmu.tmxl` | `arch_tlb_flush`; part of the provider |
| `kernel/arch/x86/switch.tmxl` | `arch_enter` (was `proc_enter`), `proc_returned`, `proc_trap`, `proc_index_trap`, `arch_leave` (was `proc_leave`), `arch_away` (was `proc_away_now`), `arch_yield` (was `proc_yield_now`), the five gates with their entries, the `arch_gate_*` names |
| `kernel/arch/x86/cores.tmxl` | from `smp.tmxl`: the trampoline, `SmpBoot`, INIT and SIPI, the cores' IDT and `core_vector`, `core_start`, `core_entry`, the APIC of a core, `smp_init`, `smp_possible`, `smp_note_page`, `smp_start_cores`, `smp_answer`; `cores_probe` (was `proc_core_probe`) and the `arch_core_*` names |
| `kernel/arch/x86/kernel.tmxl` | the provider for programs that reach `proc.tmxl` or `smp.tmxl`: `arch.tmxl`, `switch.tmxl`, `cores.tmxl` |
| `kernel/arch/x86/root.tmxl`, `boot.tmxl` | use `kernel.tmxl`; `arch_boot_tables` calls `smp_note_page` |
| `kernel/smp.tmxl` | the `Core` mailbox, `core_trap`'s decisions, the core's loop, `core_begin`, the jobs, `smp_restart`, `smp_wake` |
| `kernel/proc.tmxl` | the process table and the services, with `proc_why`, `proc_ret`, `proc_trap_rip`, `proc_ctx` and `proc_cur_ctx`, which the switch reads and writes |

### The names

| Name | x86 | Stand-in |
| --- | --- | --- |
| `arch_ctx_init()` | reads the kernel's selectors | nothing |
| `arch_ctx_pc(c)` | `rip` | `pc` |
| `arch_ctx_call(c, pc, top, back)`, `arch_ctx_call_arg(c, pc, top, back, arg)` | clears the context, puts `back` (and `arg` above it) below `top` and points `rip` and `rsp` there | clears it, sets `pc` and `sp` |
| `arch_ctx_gate_arg(c, k)` | argument `k` of the four of `sys.call`, n first, from the program's stack | 0 |
| `arch_ctx_return(c, value)` | returns from the call: `rax`, `rip` from the stack, `rsp` + 8 | keeps `value` |
| `arch_ctx_save(c, f)` | every register of the frame | `pc` and `sp` |
| `arch_frame_pc(f)`, `arch_frame_vector(f)` | `rip`, the vector | the fields |
| `arch_frame_missing(f)` | a page fault on a page that is not there | false |
| `arch_frame_fault_addr(f)` | cr2 for a page fault, else 0 | the field |
| `arch_frame_resume(f, sp, pc)` | `rip`, `rsp`, interrupts on | the fields |
| `arch_tlb_flush()` | reloads cr3 | nothing |
| `arch_enter(c)`, `arch_leave(why)`, `arch_yield()`, `arch_away()` | the switch's asm, called directly | nothing |
| `arch_gate_call`, `_write`, `_trap`, `_index`, `_return` | the gates' addresses | 0 |
| `arch_core_enter(c)`, `arch_core_sleep()`, `arch_core_halt()`, `arch_fault_now()` | the cores' asm | nothing |
| `arch_core_eoi()`, `arch_core_answer()`, `arch_core_wake(id)` | the EOI, vector 51 to the first core, vector 52 to the APIC id | nothing |
| `arch_core_timer(steps)`, `arch_core_timer_stop()` | the APIC timer one-shot, stopped | nothing |
| `arch_core_probe()` | the probe's address | 0 |
| `arch_core_restart(k) -> bool` | frees the TSS, starts the core | false |
| `arch_core_trap_kind(f)` | `ARCH_TRAP_SPURIOUS` (255), `_TICK` (32), `_WAKE` (52), `_FAULT` (below 32), `_OTHER` | `ARCH_TRAP_OTHER` |

### How it fits

- Every host test uses one provider: the stand-ins, `arch.tmxl`, or
  `kernel.tmxl` when it reaches `proc.tmxl` or `smp.tmxl` (26 tests, the
  lesson 12 solutions). `switch.tmxl` and `cores.tmxl` use `kernel.tmxl`
  themselves, so each checks alone.
- `core_entry` calls `core_start`, which sets the GS base, the IDT, the
  TSS and the APIC and then calls `core_begin` of `smp.tmxl`;
  `core_vector`'s entries call `core_trap`, which asks
  `arch_core_trap_kind` and decides as before.
- The gates still test `smp_on` before they read the GS base.

### Tests

- Every host test; `proc_test` takes the gate's address from
  `arch_gate_call`; `idt_test` and `hpet_test` take the x86 provider, and
  `idt_test` counts every handler of its program.
- The VS Code extension takes `kernel.tmxl` for `smp.tmxl` and
  `shell.tmxl` and finds `arch_enter` in `switch.tmxl`
  (`features.test.js`); `IrqFrame` is looked up in `ctx.tmxl`.
- Tier 3 on `tamxos-next`, once under SeaBIOS, and `selfhost-test`.

## M85c, step 3 – The MMU, port I/O and the run area (1.6.4)

The decision is ADR 0124. M85c is reached with it; M85d moves the
hypervisor.

### Files

| File | Holds |
| --- | --- |
| `kernel/arch/x86/mmu.tmxl` | `arch_mmu_*` and `arch_tlb_*`, `IA32_EFER` (from `cores.tmxl`), the asm `arch_mmu_global_on` (was `paging_set_pge`), `arch_tlb_flush_global` (was `paging_flush_global`), `arch_mmu_write_protect` (was `paging_set_wp`) and `mmu_ext_features` (was `paging_cpu_has_giant` and `paging_cpu_has_nx`) |
| `kernel/arch/x86/io.tmxl` | `arch_io_read8`, `16`, `32`, `arch_io_write8`, `16`, `32`; part of the provider |
| `kernel/arch/x86/switch.tmxl` | adds `arch_run_call` (was `run_call`), `run_trap`, `run_index_trap`, their entries, `arch_gate_run_trap` and `arch_gate_run_index` |
| `kernel/arch/x86/ctx.tmxl` | adds `arch_frame_error` |
| `kernel/paging.tmxl` | the table logic, the `PAGE_*` bits, `paging_dry_run`, `paging_split_giant`; the processor through `arch_mmu_*` and `arch_tlb_*` |
| `kernel/winmap.tmxl` | `win_flush` calls `arch_tlb_flush_page` |
| `kernel/net/virtio_net.tmxl`, `kernel/virtio_blk.tmxl` | the window's first port as a number (`vio_base`, `virtio_isr_port`, `blk_base`), read and written through `arch_io_*`; `virtio_blk` by register index (`blk_r8` to `blk_w32`) |
| `kernel/tamxl/run.tmxl` | `RunContext`, `IndexFault` and the outcome, which the switch's asm writes; the frame through `arch_frame_*` |
| `seed/src/split_tests.rs` | the seed test over `use` lines and the check for aarch64 |

### The names

| Name | x86 | Stand-in |
| --- | --- | --- |
| `arch_mmu_load(root)` | loads cr3 | nothing |
| `arch_mmu_global_on()` | sets CR4.PGE | nothing |
| `arch_mmu_has_giant() -> bool` | CPUID 0x80000001, EDX bit 26 | false |
| `arch_mmu_no_exec() -> bool` (`in boot`) | EDX bit 20, then EFER.NXE | false |
| `arch_mmu_write_protect()` | sets CR0.WP | nothing |
| `arch_tlb_flush_page(virt)` | `invlpg` | nothing |
| `arch_tlb_flush_global()` | CR4.PGE off and on | nothing |
| `arch_io_read8(port)` to `arch_io_write32(port, v)` | `in` and `out` | all ones, nothing |
| `arch_frame_error(f)` | the error code | 0 |
| `arch_run_call(entry) -> u64` | the call into the run area, called directly | 0 |
| `arch_gate_run_trap()`, `arch_gate_run_index()` | the traps' addresses | 0 |

### How it fits

- `paging.tmxl` still leaves the processor alone under `paging_dry_run`;
  the table logic, `paging_split_giant` and `CR0.WP` behave as before.
- The `PAGE_*` and `WIN_*` bits are x86's entry format and stay portable
  until M88 gives both table logics helpers for entries (ADR 0124); the
  uncached mapping of PCI goes with them.
- `kernel.tmxl` is the provider of every program that reaches
  `proc.tmxl`, `smp.tmxl` or `tamxl/run.tmxl`.

### Checked for aarch64

`seed/src/split_tests.rs`: `portable_files_never_use_arch` walks every
`.tmxl` under `kernel/` outside `kernel/arch/` and the test folders and
fails on a `use` of a file under `kernel/arch/`;
`portable_files_check_for_aarch64` checks them for aarch64 in one program
with the stand-ins. It leaves out what reaches a file of `HYPERVISOR`
(25 files besides the 16 named, among them `main.tmxl`, `proc.tmxl`,
`smp.tmxl`, `shell.tmxl` and `desktop.tmxl`) and the fragments of
`FRAGMENTS` whose owner it leaves out (`deskshort.tmxl`, `sched.tmxl`,
`shellsnd.tmxl`, `shellstick.tmxl`); 139 files check. M85d empties both
lists.

### Tests

- Every host test; `run_test` takes `kernel.tmxl` and the trap's address
  from `arch_gate_run_trap`.
- `cargo test`: the two tests of the split; `win_flush` back on
  `cpu.invlpg` or `use "arch/x86/io.tmxl"` in `kernel/blk.tmxl` turns
  them red.
- The VS Code extension takes `kernel.tmxl` for `tamxl/run.tmxl` and finds
  `arch_run_call` in `switch.tmxl`; its grammar test reads the asm of
  `switch.tmxl`.
- Tier 3 on `tamxos-next`, once under SeaBIOS, and `selfhost-test`.

## M85d, step 1 – The hypervisor under kernel/virt (1.6.5)

The decision is ADR 0125. Step 2 puts the hypervisor behind names and
ends M85.

### Files

| File | Holds |
| --- | --- |
| `kernel/virt/` | from `kernel/`: `guest.tmxl`, `vmx.tmxl`, `ept.tmxl`, `vmexit.tmxl`, `vm.tmxl`, `vmapic.tmxl`, `vmargs.tmxl`, `vmblk.tmxl`, `vmboot.tmxl`, `vmcpuid.tmxl`, `vmdev.tmxl`, `vmdisk.tmxl`, `vmfwd.tmxl`, `vmint.tmxl`, `vmmsr.tmxl`, `vmnet.tmxl`, `vmpass.tmxl`, `vmpci.tmxl`, `vmpic.tmxl`, `vmserial.tmxl`, `vmshm.tmxl`, `vmvcon.tmxl`, `vmvirtio.tmxl`, `vmvirtq.tmxl`, `vmvsock.tmxl`, `guestmem.tmxl`, `virt.tmxl`, `iommu.tmxl`, `shellvm.tmxl`, `shellvirt.tmxl`, `shelliommu.tmxl` |
| `kernel/virt/tests/` | their 26 host tests from `kernel/tests/` |
| `kernel/net/vmtap.tmxl`, `kernel/shellmachine.tmxl` | stay: the network's side of a guest's card and the shell's `machine` |
| `seed/src/split_tests.rs` | `HYPERVISOR` names the new paths |

### Tests

- Every host test from its new place, `cargo test`, the VS Code
  extension's tests.
- On `tamxos-next` tier 1, the scripts of the hypervisor (`proc-test`,
  `smp-test`, `virt-test`, `vm-test`, `vm-linux-test`, `guest-test`,
  `pass-test`) and the core set.

## M85d, step 2 – The hypervisor behind names (1.6.6)

The decision is ADR 0126. It ends M85: every portable file of `kernel/`
checks for aarch64.

### Files

| File | Holds |
| --- | --- |
| `kernel/virt/hyp.tmxl` | the hypervisor's provider on x86: uses `kernel/arch/x86/kernel.tmxl`, `smp.tmxl`, `proc.tmxl`, `shell.tmxl` and the hypervisor's files; `virt_boot`, `virt_poll`, `virt_core_off`, `virt_core_run` (was `core_run_guest` of `smp.tmxl`), `virt_guest_frames`, `virt_guest_entry`, `virt_guest_end`, `virt_guest_pending`, `virt_streams_close` |
| `kernel/virt/none.tmxl` | the same names without a hypervisor, with `VmAsk`, the services and the shell's names |
| `kernel/virt/vmsys.tmxl` | from `proc.tmxl`: the guest services as `virt_sys_guest_ask`, `_shm`, `_open`, `_read`, `_find`, the new `_close`, with `vmsys_wait` (was `proc_guest_wait`) and `vmsys_ask_msg` |
| `kernel/virt/screenshare.tmxl`, `tests/screenshare_test.tmxl` | moved from `kernel/` and `kernel/tests/` |
| `kernel/virt/shellvirt.tmxl` | adds `shell_machine_virt` (the `vmx:` and `iommu:` lines of `machine`) and `shell_put_screenshare` (the display line's part about a guest) |
| `kernel/arch/x86/kernel.tmxl` | uses `../../virt/hyp.tmxl` |
| `kernel/arch/x86/fpu.tmxl`, `pit.tmxl` | `arch_fpu_fresh`, `arch_fpu_load`, `arch_fpu_save`, `arch_core_fpu_load`, `arch_core_fpu_save`, `arch_fpu_reset`, `ARCH_FPU_BYTES` (were `fpu_*`, `core_fpu_*`, `FPU_BYTES`); `arch_us`, `arch_since` (were `timer_us`, `timer_since`) and the new `arch_cycles_per_ms` |
| `kernel/arch/test/arch.tmxl`, `boot.tmxl` | the FPU's and the timer's stand-ins; `boot.tmxl` new with the boot steps' stand-ins |
| `kernel/proc.tmxl`, `smp.tmxl`, `main.tmxl`, `shell.tmxl`, `shellmachine.tmxl` | no `use` of `kernel/virt/`; the names above |

### The names without a hypervisor

| Name | `none.tmxl` |
| --- | --- |
| `virt_boot`, `virt_poll`, `virt_core_off`, `virt_core_run`, `virt_guest_entry`, `virt_guest_end`, `virt_streams_close` | nothing |
| `virt_guest_frames`, `virt_guest_pending` | 0, false |
| `virt_sys_guest_ask`, `_open` | "no guest" (1) |
| `virt_sys_guest_read`, `_close` | "no stream" (7) |
| `virt_sys_guest_find`, `_shm` | 0 |
| `shell_cmd_vm`, `shell_cmd_iommu`, `shell_machine_virt` | `vmx: not available`, `iommu: none`, `vmx: no` and `iommu: none` |
| `shell_cmd_virt` | `virt: no hypervisor on this target` |
| `shell_put_screenshare`, `shell_vm_key`, `shell_vm_ask_abort` | nothing |
| `shell_vm_step`, `shell_vm_ask_step`, `shell_vm_stream_step`, `shell_in_console` | false |

### How it fits

- The root and every host test that takes `kernel.tmxl` have the
  hypervisor, as before; `hyp.tmxl` uses `kernel.tmxl`, so it checks
  alone.
- The seed test checks the 152 portable files of `kernel/` for aarch64
  in one program with `kernel/arch/test/arch.tmxl`, `boot.tmxl` and
  `kernel/virt/none.tmxl`, and fails on a `use` under `kernel/arch/` or
  `kernel/virt/`; `HYPERVISOR` and `FRAGMENTS` are gone.
- The installer reads `machine` in the same words.

### Tests

- Every host test; `proc_test` and `shell_test` call the services by
  their `virt_sys_guest_*` names. `cargo test`: a `use "virt/vm.tmxl"` in
  `kernel/blk.tmxl` turns the split test red.
- The whole suite on `tamxos-next`, once under SeaBIOS, and
  `selfhost-test`.
