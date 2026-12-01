# ADR 0063 – Processors that scale

Status: accepted (M48)

## Context

Since M37 TamXOs starts the cores the MADT lists, but at most eight:
the mailboxes were a static `[Core; 8]`, the MADT parser kept eight
8-bit APIC ids from local APIC entries only, the local APIC was driven
through its MMIO page with 8-bit destinations, and each core was
started on its own with INIT, SIPI and a wait of at least 30 ms. The
trampoline needed page tables below 4 GiB, and a core (and the first
core's main loop) could check for work and then halt over a wake that
came in between, until the next tick. Threads (M51) and a scheduler on
every core (M52) need atomic instructions, which neither assembler had.

## Decision

- **Every enabled processor of the MADT.** `acpi_parse_madt` counts the
  local APIC (type 0) and x2APIC (type 9) entries first and keeps
  every enabled one once, as 32-bit ids: up to 16 in place, more in
  frames from the hook `acpi_ids_alloc`. I/O APICs: up to 128.
- **x2APIC where the processor has it.** `lapic_init` switches the
  local APIC into x2APIC mode when CPUID says so or the firmware chose
  it; registers are then MSRs (`0x800 + offset / 16`), `lapic_id` is 32
  bits and `lapic_ipi` writes the ICR at once. The cores follow the
  first core's mode (`core_x2`). Devices are still routed to the first
  core, whose id is below 256.
- **Mailboxes from the frame allocator.** `core_slots` points at
  `smp_count` records taken at boot; `smp_ids` and `smp_stacks` hold
  every core's APIC id and stack top by index.
- **All cores at once.** `smp_start_cores` sends INIT to every core,
  then SIPI, a second SIPI to the silent ones, and waits up to 25 ticks
  for all. The trampoline finds its core's index by its APIC id (CPUID
  leaf 1, or 0x0B in x2APIC mode) in `smp_ids`, takes its stack from
  `smp_stacks`, and loads the full `cr3` in long mode; the 32-bit part
  uses a copy of the PML4 below 4 GiB when the kernel's lies above.
  A restart of one core uses the same path.
- **No lost wake.** A core checks its mailbox with interrupts off and
  sleeps with `sti; hlt` (`core_sleep`); the main loop counts device
  wakes in `irq_wakes` and does the same (`kernel_sleep`).
- **Atomics in both assemblers.** `cmpxchg`, `xadd`, `xchg` with
  memory, `mfence` and a `lock` prefix word for `add`, `or`, `and`,
  `sub`, `xor`, `inc`, `dec`, `not`, `neg`, `cmpxchg` and `xadd` with a
  memory destination, the same bytes from the seed and the port.

## Consequences

- 64 cores start in 30 ms on `tamxos-next`; `cores-test` boots 1, 16
  and 64 cores and 16 with x2APIC off (`/data/machine` takes a CPU flag
  as a third word).
- More than 255 cores need interrupt remapping for devices beyond the
  first core; that waits for M52, which routes interrupts to kernel
  cores.
- The reserve's floor counts the cores that answered (`smp_online`).
- Services still run on the first core; M52 and M53 change that.
