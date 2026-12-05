# M48 – Processors that scale

ADR 0063 decides the shape; this page holds the details. Version 0.24.0.

## The pieces

| File | What |
| --- | --- |
| `kernel/arch/x86/acpi.tmxl` | `acpi_madt_cpu`, `acpi_add_cpu`, `acpi_cpu_ids` (`@u32`), `acpi_ids_alloc`, 128 I/O APICs |
| `kernel/arch/x86/lapic.tmxl` | `lapic_x2`, `lapic_x2_read`, `lapic_x2_write`, `lapic_cpu_has_x2`, `lapic_id` (32 bits), `lapic_ipi` |
| `kernel/smp.tmxl` (the x86 parts since M85c in `kernel/arch/x86/cores.tmxl`) | `core_slots` (`@Core`), `smp_ids`, `smp_stacks`, `smp_started`, `smp_online`, `smp_start_cores`, `smp_block_fill`, `smp_room`, `core_x2`, `core_sleep` (since M85c `arch_core_sleep`), the trampoline's search |
| `kernel/irq.tmxl` | `irq_wakes`, counted by the handlers of vectors 33, 43, 44, 48, 49, 50 and 51 |
| `kernel/main.tmxl` | `kernel_sleep` (since M85c `arch_sleep` in `kernel/arch/x86/boot.tmxl`), the main loop's sleep with interrupts off |
| `kernel/arch/x86/ioapic.tmxl` | 128 I/O APICs |
| `seed/src/x86`, `seed/src/asm`, `kernel/tamxl/x86.tmxl`, `kernel/tamxl/asm.tmxl` | `cmpxchg`, `xadd`, `xchg` with memory, `mfence`, `lock` |
| `docker/run-qemu.sh` | `/data/machine` with a third word, a CPU flag such as `x2apic=off` |

## The block and the trampoline

```
SMP_BLOCK 0x8F00
  0x00 cr3       low copy of the PML4 for the 32-bit part
  0x08 cr4
  0x10 efer
  0x18 cr0
  0x20 gdtr
  0x28 idtr
  0x30 entry     core_entry
  0x38 x2        1 when the cores run x2APIC mode
  0x40 ids       smp_ids, u32 per core index
  0x48 count     smp_count
  0x50 stacks    smp_stacks, the stack top per core index
  0x58 cr3_full  the kernel's cr3
SMP_GDTR 0x8F70, SMP_GDT 0x8F80
```

The 16- and 32-bit parts are as in M37. In long mode a core loads
`cr3_full`, the GDT and the IDT, reads its APIC id (CPUID leaf 1 bits
24 to 31, or leaf 0x0B EDX with `x2`), finds it in `ids`, takes
`stacks[i]` and jumps to `entry` with the index in `rax`. A core whose
id is missing halts. Since nothing in the block belongs to one core,
every core can run the trampoline at the same time.

`smp_start_cores(first, last)` marks the cores `CORE_OFF`, sends INIT
to each, waits 2 ticks, sends SIPI to each, waits a tick, sends a second
SIPI to those not `CORE_IDLE` yet, and waits up to 25 ticks for all.
`core_start` sets `CORE_IDLE` last. `smp_restart(k)` calls it for one
core.

## x2APIC

| | xAPIC | x2APIC |
| --- | --- | --- |
| registers | MMIO page, uncached | MSR `0x800 + offset / 16` |
| id | bits 24 to 31 of register 0x20 | register 0x20, 32 bits |
| ICR | high word, then low word, wait for the pending bit | MSR `0x830`, destination in bits 32 to 63 |
| switch | base MSR bit 11 | base MSR bits 10 and 11, on every core |

The I/O APIC and MSI still target the first core by its id, which must
be below 256.

## Tests

- `acpi_test` 26 to 29: a MADT with four local APIC entries and 300
  x2APIC entries, one of each disabled and three listed twice: 299 ids
  in the hook's room, in MADT order; without room the first 16.
- `proc_test` plays a core with a mailbox of its own.
- Seed `atomics` and `atomics_and_lock`, `x86_test` 300 to 340 and
  `asm_test` 330 to 334: the encodings and the `lock` errors in both
  assemblers.
- `scripts/cores-test.ps1` on `tamxos-next`: 1, 16 and 64 cores and 16
  with `x2apic=off`; the smp line with its mode and start time under a
  second, the selftest, `cores`, `top` and the reserve's floor per core.

## Notes from later rounds

- Rule: code that checks for work and then halts does so with
  interrupts off and `sti; hlt` (`core_sleep`, `kernel_sleep`), so a
  wake between the check and the halt is not lost; a handler that only
  wakes the main loop counts `irq_wakes`.
- Rule: the block's layout at `0x8F00` and the trampoline change
  together.
- `acpi_parse_madt` keeps every enabled local APIC and x2APIC entry as
  a 32-bit id; more than 16 come from `acpi_ids_alloc`. Host tests that
  play a core point `core_slots` at a record of their own.
