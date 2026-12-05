# ADR 0123 – The cores and the switch under kernel/arch/x86

Status: accepted (1.6.3)

## Context

After step 1 (ADR 0122) `kernel/smp.tmxl` and `kernel/proc.tmxl` still
held x86 code: the trampoline, INIT and SIPI, the cores' IDT and
interrupt entries, the local APIC of every core, the asm that enters a
process and the gates a program calls. Portable code read the saved
registers (`rip`, `rsp`, `rax`, the selectors) and the interrupt frame
field by field. That x86 code reads the process table and the cores'
mailboxes, and the switch's asm names `proc.tmxl`'s statics, so the
closed provider `arch.tmxl` cannot hold it.

## Decision

- **Records per architecture:** `ProcCtx` and `IrqFrame` move to
  `kernel/arch/x86/ctx.tmxl`, part of the provider. Portable code reaches
  their fields only through `arch_ctx_*` and `arch_frame_*`: the address a
  context resumes at, a context that calls an entry with a return
  address (and one argument), the arguments of the call gate, the return
  from it, saving a frame, and a frame's pc, vector, missing page, fault
  address and resumption. `arch_tlb_flush` (`mmu.tmxl`) replaces the
  reloads of cr3.
- **A second x86 provider:** `kernel/arch/x86/switch.tmxl` (entering a
  process, the ways back, the gates) and `kernel/arch/x86/cores.tmxl`
  (the start of the cores, their IDT, APICs, timers and the answer and
  wake interrupts) read `proc.tmxl` and `smp.tmxl` by name.
  `kernel/arch/x86/kernel.tmxl` uses `arch.tmxl`, `switch.tmxl` and
  `cores.tmxl`; the root and every host test that reaches `proc.tmxl` or
  `smp.tmxl` use it instead of `arch.tmxl`.
- **Portable callers get `arch_*` names:** `arch_enter`, `arch_leave`,
  `arch_yield`, `arch_away`, `arch_gate_call`, `_write`, `_trap`,
  `_index`, `_return`, `arch_core_enter`, `arch_core_eoi`,
  `arch_core_answer`, `arch_core_wake`, `arch_core_timer`,
  `arch_core_timer_stop`, `arch_core_sleep`, `arch_core_halt`,
  `arch_fault_now`, `arch_core_probe`, `arch_core_restart` and
  `arch_core_trap_kind` with `ARCH_TRAP_*`. The stand-ins define them
  all, with contexts and frames that hold a pc and a stack only.
- **What stays portable:** `proc_why`, `proc_ret`, `proc_trap_rip`,
  `proc_ctx` and `proc_cur_ctx`, which the switch's asm writes and reads;
  the `Core` mailbox, whose first fields keep their order; the decisions
  of `core_trap`, the core's loop and `core_begin`, which the x86 start
  calls.

## Consequences

- `smp.tmxl` and `proc.tmxl` hold no asm, no `handler` and no x86
  intrinsic beyond `cli`, `sti`, `hlt` and `pause`; both still reach the
  hypervisor until M85d.
- `idt_test` and `hpet_test` take the x86 provider, since the stand-ins'
  `IrqFrame` has no x86 fields; `idt_test` counts the handlers of its
  program.
- `smp_note_page` runs in `arch_boot_tables`, before `pmm_init`; it only
  reads the memory map.
- The VS Code extension takes `kernel.tmxl` for a file that reaches
  `smp.tmxl` or `proc.tmxl`.
