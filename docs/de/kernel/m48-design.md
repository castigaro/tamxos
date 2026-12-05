*Deutsche Fassung von [docs/kernel/m48-design.md](../../kernel/m48-design.md); das englische Original ist maßgeblich.*

# M48 – Prozessoren, die skalieren

ADR 0063 legt die Form fest; diese Seite enthält die Einzelheiten. Version 0.24.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/arch/x86/acpi.tmxl` | `acpi_madt_cpu`, `acpi_add_cpu`, `acpi_cpu_ids` (`@u32`), `acpi_ids_alloc`, 128 I/O-APICs |
| `kernel/arch/x86/lapic.tmxl` | `lapic_x2`, `lapic_x2_read`, `lapic_x2_write`, `lapic_cpu_has_x2`, `lapic_id` (32 Bit), `lapic_ipi` |
| `kernel/smp.tmxl` (die x86-Teile seit M85c in `kernel/arch/x86/cores.tmxl`) | `core_slots` (`@Core`), `smp_ids`, `smp_stacks`, `smp_started`, `smp_online`, `smp_start_cores`, `smp_block_fill`, `smp_room`, `core_x2`, `core_sleep` (seit M85c `arch_core_sleep`), die Suche des Trampolins |
| `kernel/irq.tmxl` | `irq_wakes`, gezählt von den Handlern der Vektoren 33, 43, 44, 48, 49, 50 und 51 |
| `kernel/main.tmxl` | `kernel_sleep` (seit M85c `arch_sleep` in `kernel/arch/x86/boot.tmxl`), der Schlaf der Hauptschleife bei gesperrten Interrupts |
| `kernel/arch/x86/ioapic.tmxl` | 128 I/O-APICs |
| `seed/src/x86`, `seed/src/asm`, `kernel/tamxl/x86.tmxl`, `kernel/tamxl/asm.tmxl` | `cmpxchg`, `xadd`, `xchg` mit Speicher, `mfence`, `lock` |
| `docker/run-qemu.sh` | `/data/machine` mit einem dritten Wort, einem CPU-Flag wie `x2apic=off` |

## Der Block und das Trampolin

```
SMP_BLOCK 0x8F00
  0x00 cr3       Kopie der PML4 unterhalb von 4 GiB für den 32-Bit-Teil
  0x08 cr4
  0x10 efer
  0x18 cr0
  0x20 gdtr
  0x28 idtr
  0x30 entry     core_entry
  0x38 x2        1, wenn die Kerne im x2APIC-Modus laufen
  0x40 ids       smp_ids, u32 je Kernindex
  0x48 count     smp_count
  0x50 stacks    smp_stacks, das Stack-Ende je Kernindex
  0x58 cr3_full  das cr3 des Kernels
SMP_GDTR 0x8F70, SMP_GDT 0x8F80
```

Der 16- und der 32-Bit-Teil sind wie in M37. Im Long Mode lädt ein Kern
`cr3_full`, die GDT und die IDT, liest seine APIC-ID (CPUID Leaf 1 Bits
24 bis 31, oder Leaf 0x0B EDX mit `x2`), sucht sie in `ids`, nimmt
`stacks[i]` und springt mit dem Index in `rax` nach `entry`. Ein Kern,
dessen ID fehlt, hält an. Da nichts im Block einem einzelnen Kern
gehört, können alle Kerne das Trampolin gleichzeitig durchlaufen.

`smp_start_cores(first, last)` setzt die Kerne auf `CORE_OFF`, schickt
jedem INIT, wartet 2 Ticks, schickt jedem SIPI, wartet einen Tick,
schickt denen, die noch nicht `CORE_IDLE` sind, ein zweites SIPI und
wartet bis zu 25 Ticks auf alle. `core_start` setzt `CORE_IDLE` zuletzt.
`smp_restart(k)` ruft es für einen Kern auf.

## x2APIC

| | xAPIC | x2APIC |
| --- | --- | --- |
| Register | MMIO-Seite, ungecacht | MSR `0x800 + Offset / 16` |
| ID | Bits 24 bis 31 von Register 0x20 | Register 0x20, 32 Bit |
| ICR | erst das obere, dann das untere Wort, auf das Pending-Bit warten | MSR `0x830`, Ziel in Bits 32 bis 63 |
| Umschalten | Bit 11 des Basis-MSR | Bits 10 und 11 des Basis-MSR, auf jedem Kern |

Der I/O-APIC und MSI zielen weiter auf den ersten Kern mit seiner ID,
die unter 256 liegen muss.

## Tests

- `acpi_test` 26 bis 29: eine MADT mit vier Local-APIC- und 300
  x2APIC-Einträgen, je einer abgeschaltet und drei doppelt: 299 IDs im
  Platz des Hooks, in MADT-Reihenfolge; ohne Platz die ersten 16.
- `proc_test` spielt einen Kern mit eigenem Postfach.
- Seed `atomics` und `atomics_and_lock`, `x86_test` 300 bis 340 und
  `asm_test` 330 bis 334: die Kodierungen und die `lock`-Fehler in beiden
  Assemblern.
- `scripts/cores-test.ps1` auf `tamxos-next`: 1, 16 und 64 Kerne und 16
  mit `x2apic=off`; die smp-Zeile mit Modus und Startzeit unter einer
  Sekunde, der Selbsttest, `cores`, `top` und der Grundwert der Reserve je
  Kern.

## Hinweise aus späteren Runden

- Regel: Code, der nach Arbeit sieht und dann anhält, tut das mit
  ausgeschalteten Interrupts und `sti; hlt` (`core_sleep`,
  `kernel_sleep`), damit ein Wecken zwischen Prüfung und Halt nicht
  verloren geht; ein Handler, der nur die Hauptschleife weckt, zählt
  `irq_wakes`.
- Regel: Das Layout des Blocks bei `0x8F00` und das Trampolin ändern
  sich zusammen.
- `acpi_parse_madt` behält jeden aktivierten Local-APIC- und
  x2APIC-Eintrag als 32-Bit-ID; mehr als 16 kommen aus `acpi_ids_alloc`.
  Host-Tests, die einen Kern spielen, lassen `core_slots` auf einen
  eigenen Record zeigen.
