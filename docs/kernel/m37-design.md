# M37 – Several cores

ADR 0052 decides the shape; this page holds the plan and the details.
Version 0.14.0.

## The pieces

| File | What |
| --- | --- |
| `kernel/arch/x86/acpi.tmxl` | the MADT's enabled local APIC ids in `acpi_cpu_ids` |
| `kernel/smp.tmxl` (the x86 parts since M85c in `kernel/arch/x86/cores.tmxl`) | the trampoline, starting the cores, the cores' IDT, the `Core` mailboxes, `core_start`, `core_loop` and `core_trap` (`in core`), the IPIs |
| `kernel/proc.tmxl` | the gates, `proc_cores` handing processes to cores and taking them back, `kill` of a process on a core, `selftest: smp` |
| `kernel/shell.tmxl` | `start -t`, the core in `ps`, the load of every core in `top` |
| `kernel/main.tmxl` | `smp_note_page` after `pmm_init`, `smp_init` before the selftest |
| `seed/src/lang/` | the context `core`, statics `in core`, core-safety |
| `kernel/tamxl/` | the same in the self-hosted parser and checker |
| `kernel/tamxl/gen.tmxl` | 8192 procedures instead of 4096: the kernel passed 4096 with this round |
| `docker/run-qemu.sh`, `docker/compose.yml`, `docker/instance-next.env` | `TAMXOS_SMP` |
| `kernel/tests/proc_test.tmxl` | section 43: the mailbox protocol with a core played by the test |
| `scripts/smp-test.ps1` | the cores on `tamxos-next` |

## Starting a core

The trampoline `smp_trampoline` is one `asm proc`. Its first two
instructions (64-bit) return the address of its label `.start`; the
bytes from there are copied to `0x8000`. Labels in an `asm proc` are
offsets from the procedure's start, so the code uses `label - .start`
plus the constant base `0x8000` for its two far jumps:

1. `bits 16` at `0x0800:0000`: `cli`, `ds = cs`, `lgdt` of a small GDT
   in the page (null, 64-bit code `0x08`, data `0x10`, 32-bit code
   `0x18`, 32-bit data `0x20`), `CR0.PE`, `jmp dword 0x18:…`.
2. `bits 32`: data segments `0x20`, `CR4`, `CR3` and `EFER` (LME and
   NXE) from the parameter block at `0x8F00`, then `CR0` with paging,
   `jmp 0x08:…`.
3. `bits 64`: data segments `0x10`, `lgdt` of the kernel's `gdtr`
   (same selectors), `lidt` of the cores' IDT, `rsp` and the core's
   index from the block, and a jump to `core_entry`, whose address the
   block holds.

The block (`SmpBoot` at `0x8F00`): `cr3`, `cr4` (PSE, PAE, PGE, OSFXSR
and OSXMMEXCPT of the first core's; PCIDE could not be set before long
mode), `efer`, `cr0`, the kernel `gdtr` address, the cores' `idtr`
address, the stack top, the entry, the index, and `alive`, which the
core sets. The first core writes the small GDT and its pointer at
`0x8F70`. The page is made executable with `paging_allow_exec`; `pmm`
never hands out the first MiB, and `smp_note_page` checks while the
BootInfo still exists that the memory map calls the page usable.

`core_entry` (`asm proc ... in core`) calls `core_start(index)`, which
sets `IA32_GS_BASE` to the core's `Core` record – code on a core finds
its mailbox through `rdmsr 0xC0000101`; on the first core `GS` base is
0, since `gdt_reload_segments` loaded `gs` with a selector of base 0 –,
loads the cores' IDT, enables the local APIC (spurious vector 255,
LINT0 and error masked), starts the timer periodic with the first
core's calibrated `timer_counts`, sets `alive`, enables interrupts and
enters `core_loop`: wait with `hlt` until `go != done`, run the
process with `core_enter` (since M85c `arch_core_enter` in `kernel/arch/x86/cores.tmxl`), raise `done`, send vector 51 to the first
core.

The first core starts the cores one by one: the block, INIT (ICR
`0x4500`), 2 ticks, SIPI with vector `0x08` (ICR `0x4608`), 1 tick, a
second SIPI unless `alive`, then up to 20 ticks for `alive`. Every core
has a stack of 64 KiB from `pmm_alloc_contiguous`. Without a local
APIC, with one entry in the MADT, page tables above 4 GiB, the page
not usable or no calibrated APIC timer, the boot log says `smp: 1 cpu
(<why>)` and the scheduler of M34 stays alone.

## The mailbox

`record Core` in `kernel/smp.tmxl` starts with `kernel_rsp`,
`recover_rip`, `ctx` (the process's `ProcCtx`), `why`, `ret`,
`trap_rip` and `index`, whose offsets the asm procedures use; then the
core's APIC id and state (`CORE_OFF`, `CORE_IDLE`, `CORE_DEAD`), `go`
(raised by the first core) and `done` (raised by the core), `running`,
the process's region `base` and `cap`, `slice`, `ticks` of this run,
`busy` since boot, `stop`, the fault fields, `held` (the process in the
mailbox; `proc` is a keyword) and the load of the last second.
`static core_slots : [Core; 8] in core`.

`proc_poll` calls `proc_cores` before it picks a process for the first
core:

1. For every core with a process and `done == go`: copy `ctx` back,
   add `ticks`, and act on `why` with `proc_after`; `CORE_WHY_SERVICE`
   makes the process ready, and since its `rip` is the gate, it stays
   with the first core. A raised kill ends it now.
2. For every idle core: the next ready process whose `ctx.rip` lies in
   its region goes there (`proc_pick_core`): copy `ctx`, `base`, `cap`,
   the slice, raise `go`, IPI 52. The process is `running` with
   `core` set.
3. Then one ready process runs on the first core, as before.

`kill` of a process on a core (`proc_kill_index`) raises `stop` and
sends 52; the core gives it back with `PROC_WHY_KILLED` at once if it
runs its own code, else at its next tick, and the first core ends it
then; until then `ps` shows it `running`.

`ps` writes `cpuN` after the name for the core a process runs on, or
the last one it ran on beyond the first (`Process.last_core`); `top`
adds a line with every core's ticks in programs over the last second,
`cpu0` counted by the first core's timer while a process runs there.

`selftest: smp` (`proc_smp_selftest`) hands each core the asm procedure
`proc_core_probe` (since M85c `cores_probe` in `kernel/arch/x86/cores.tmxl`) on a page of stack, with the return gate as return
address; the probe answers its mailbox's index plus `0x5A00`.

## The gates

`proc_call_gate`, `proc_write_gate`, `proc_trap_gate` and
`proc_return_gate` are `asm proc`s whose addresses go into the slots
and the fresh stack. Each reads `smp_on`; when it is false or
`IA32_GS_BASE` is 0, it jumps to the old target (`proc_service`,
`proc_write`, `proc_trap`, `proc_returned`), which is also the way of
the host tests. Otherwise it is on a core: the call and write gates
save the process with `rip` at the gate's start and `rsp` as on entry,
so that the first core enters it at the gate, and leave with
`CORE_WHY_SERVICE`; the trap and return gates write `ret` and
`trap_rip` and leave with `PROC_WHY_BOUNDS` and `PROC_WHY_RETURNED`.
Leaving means `rsp` and `jmp` from the `Core`'s `kernel_rsp` and
`recover_rip`, which `core_enter` set.

## Interrupts on a core

The cores' IDT has entries 0 to 31, 32 (timer), 52 (wake) and 255
(spurious), all from `core_vector`: each stub pushes an error code where
the CPU does not, the vector, and the general registers in `IrqFrame`
order, calls `core_trap(frame)` and returns with `iretq`. `core_trap`:

- vector 32: EOI; while a process runs, count `ticks` and `busy`, and
  after the slice, with `rip` in the region, save the frame into `ctx`,
  `why = PROC_WHY_PREEMPTED`, and point the frame at `recover_rip`
  on `kernel_rsp`; a raised `stop` gives `PROC_WHY_KILLED` instead;
- vector 52: EOI; with `stop` and `rip` in the region, the same with
  `PROC_WHY_KILLED`;
- 0 to 31 with `rip` in the region: the fault into the mailbox,
  `PROC_WHY_FAULT`; anywhere else the core marks itself `CORE_DEAD`,
  raises `done` and halts, and the first core logs `smp: cpu N stopped
  after vector V at 0x…` once.

## The checker

- `core` is a context like `thread`: `proc f() in core`, `asm proc f()
  in core`, procedure types `proc(u64) in core`. It is not a lifetime
  name.
- `static name : T in core` marks a static as reachable from cores.
  Only `core` is allowed after a static's `in`.
- In a `core` procedure, naming a static that is not `in core` is
  `static 'procs' is not in core and cannot be used in context core`;
  `sys.write` and `sys.call` are `sys.write cannot be used in context
  core`.
- A call from `core` to an `any` procedure that is not core-safe is
  `cannot call 'touch' (context any) from context core: it uses the
  static 'procs'`, or `: it calls through a procedure value`, `: it
  uses sys.write`, `: it is an asm procedure` (since M89a only one
  whose body names a static or a procedure, ADR 0135), `: it calls 'x', which
  is not core-safe`; a call to another context is `(context thread)
  from context core` as for every context.
- Core-safety is computed after all bodies are checked: each procedure
  records the first reason in its own body and the procedures it calls
  by name; a fixed point spreads "not core-safe" from callee to caller
  among the `any` procedures. `asm proc`s are not core-safe unless `in
  core`.
- The restricted mode accepts neither `in core` nor procedures in
  `core`: `core is not allowed in a run program`.

Tests: `seed/src/lang/sema_tests.rs` (`core_*`), the self-hosted
checker's `test_core` in `kernel/tamxl/tests/check_test.tmxl` and the
parser cases in `front_test.tmxl`.

## Plan

1. Checker in the seed and its tests; then `kernel/tamxl/`.
2. `acpi` ids, `smp.tmxl` with the trampoline, start and `core_loop`
   idling; boot log `smp: 4 cpus` on `tamxos-next` with `-smp 4`, under
   UEFI and SeaBIOS.
3. The gates, the mailbox in `proc_poll`, `core_trap`; the host test
   with a played core; `selftest: smp`.
4. `ps`, `top`, `kill`, `start -t`; `scripts/smp-test.ps1`; dev-test
   with the fuzz tests on cores (`fuzz_net_test`; the web server's and
   SSH's are larger than a region and stay with `test`); the whole
   suite.
5. Docs, Lenovo.

## Open points

- A core that faults in its own code is lost until the next boot.
- Processes are not pinned; a busy process may change cores at every
  slice.
- Only the first eight cores are used, and only those in the MADT's
  local APIC entries (no x2APIC entries).

## Notes from later rounds

- The trampoline's far jumps are written as `0x8000 + .label -
  .start`. The small GDT lies at `0x8F80` (`SMP_GDT`), its pointer at
  `0x8F70` (`SMP_GDTR`).
- Rule: the first fields of `Core` and the fields of `ProcCtx` keep
  their order, since the asm procedures use their offsets.
- `kill` of a process on a core waits through `Process.kill_pending`.
- A bootstrap from before M37 does not know `core` and cannot build the
  kernel.
- Since M48 `core_slots` is a pointer to `smp_count` mailboxes and the
  trampoline finds its index by its APIC id (see the M48 design).
