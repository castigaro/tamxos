# ADR 0137 – More cores on ARM through PSCI

Status: accepted (1.10.2)

## Context

After M89b programs run on ARM, but on the first core only; `cores.tmxl`
of aarch64 starts no other (ADR 0136). The portable side of the cores
(`smp.tmxl`, ADR 0052, M48, M52) is the same on both machines. It needs
from each architecture:
- a start;
- a mailbox reached through the core word;
- `arch_core_enter` with the way back;
- the kind of each interrupt and exception, with its end;
- a timer for slices;
- an interrupt that answers the first core and one that wakes a core;
- a halt, a restart and the probe of the selftest.

QEMU's `virt` machine names its cores in `/cpus` of the device tree with
`enable-method = "psci"`. PSCI's CPU_ON starts a core at an address, with
a context id in x0 and its MMU off. QEMU's PSCI enters it at EL2 on a
machine with EL2 (`virtualization=on`). There the first core's EL1
setup does not apply, and no IRQ meant for EL1 is ever taken.

## Decision

- **The start** (`a64_smp_init` from `arch_boot_cores`):
  - The cores are every `/cpus` child with `device_type = "cpu"` whose
    `reg` (the MPIDR's affinity) is not the first core's.
  - Without PSCI, a GIC or another core, the machine keeps one core and
    says why.
  - A boot block, `A64CoreBoot`, holds the first core's SCTLR, MAIR,
    TCR, TTBR0, VBAR and CPACR, and per core its stack's top and its
    mailbox. It is cleaned to the point of coherency before every
    CPU_ON, since the core reads it with its MMU off.
  - CPU_ON (0xC4000003) gets the core's MPIDR, `a64_core_entry` and the
    core's index.
- **`a64_core_entry`** (asm): at EL2 it leaves for EL1 as the loader
  does (HCR_EL2.RW, CNTHCTL_EL2, CNTVOFF_EL2 0, CPTR_EL2, HSTR_EL2,
  `eret` to EL1h). It then loads the first core's registers, turns the
  MMU on, takes its stack and puts its mailbox into TPIDR_EL1, the core
  word. Last it calls `a64_core_start`.
- **`a64_core_start`:**
  - It sets the core's banked GIC registers: priorities for SGIs and
    PPIs, and SGI 2 (wake) and the timer's PPI enabled.
  - It turns on the core's CPU interface with the mask 0xF0.
  - It keeps the core's own CPU interface bit from ITARGETSR0 as the
    mailbox's `apic_id`, the address of a wake.
  - Then `core_begin`.
- **Exceptions:** the vectors call `a64_core_exception` when TPIDR_EL1 is
  not 0.
  - An interrupt is acknowledged, and its IAR is kept per core for
    `arch_core_eoi`. A step of the timer stops the core's timer, since
    its PPI is level-triggered.
  - An interrupt the cores do not take is ended at once. Everything else
    goes to `core_trap`.
  - `arch_core_trap_kind` gives a synchronous exception as a fault, and
    an interrupt as spurious (from 1020), the timer, the wake or another.
- **The timer:** each core arms its own virtual timer for a slice of n
  steps of 1 ms (`arch_core_timer`) and stops it after.
- **SGIs:** `arch_core_answer` sends SGI 1 to the first core, whose
  handler wakes the main loop. `arch_core_wake(id)` sends SGI 2 to the
  core whose interface bit is id. Both write GICD_SGIR.
- **The mailbox in the gates:** on a core, the call and write gates save
  the process at the gate's start in the mailbox. They keep x29, x30,
  SP_EL0, the gate as the PC and EL1t, set `why` to 8 and go back to
  `arch_core_enter`'s return; the first core then enters the process
  there and calls the service. The trap, index and return gates keep
  their values in the mailbox's `ret` and `trap_rip`.
  `arch_core_enter` keeps the core's stack and way back in the first two
  fields of the mailbox and enters its `ctx`. The asm uses the field
  offsets of `Core` up to `index`.
- **Halt and restart:** `arch_core_halt` calls CPU_OFF, so that
  `arch_core_restart` can start the core again with CPU_ON after a fault
  in its own code. PSCI's conduit becomes `in core`, since the cores
  read it.
- **The probe** reads the mailbox's index through TPIDR_EL1 and returns
  it plus 0x5A00.
- **The TLB:** every maintenance is inner shareable (`vmalle1is`,
  `vaae1is`), so a change of the tables reaches every core.

## Consequences

- TamXOs on ARM uses every core of QEMU's `virt` machine at EL1 and at
  EL2. Processes, threads, file services, pages on demand, kill and a
  core's restart work as on x86. M89 is reached.
- The Pi 400 starts its cores through a spin table, not PSCI, and its
  firmware enters at EL2. Its start comes with M91, through the same
  entry.
- Tests: `arm-boot-test` starts with 4 cores at EL2, 2 at EL1 and 1 with
  4 GiB.
  - It checks the line `smp: N cpus` and the probe of every core (`smp
    ok`), or the single core.
  - On the first start: `cores`, hello on a core, eight threads of
    `floats` and of `par count`, `par sum` over four cores and a program
    spinning on every core.
  - It also checks `cores fault 2` with the core's restart through
    CPU_OFF and CPU_ON.
  - Without the step from EL2 to EL1 in `a64_core_entry` the start at
    EL2 fails.
