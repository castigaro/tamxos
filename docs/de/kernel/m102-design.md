# M102 – Der Bildschirmspeicher mit Write-Combining (1.24.0)

x86 beschreibt den Bildschirmspeicher der Firmware mit Write-Combining
statt ungepuffert (ADR 0153).

## Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/arch/x86/mmu.tmxl` | `IA32_PAT`, `MMU_PAT`, `mmu_pat_init` |
| `kernel/arch/x86/boot.tmxl` | `arch_boot_firmware` lädt die PAT und blendet den Bildschirmspeicher ein |
| `kernel/arch/x86/cores.tmxl` | `core_start` lädt die PAT auf jedem weiteren Kern |
| `kernel/paging.tmxl` | `paging_map_screen` |
| `kernel/page_flags.tmxl` | was `PAGE_WRITE_THROUGH` auf jeder Architektur bedeutet |
| `kernel/tests/paging_test.tmxl` 101–103 | der Test |

## Die PAT

| Eintrag | PAT, PCD, PWT | Reset | Jetzt |
| --- | --- | --- | --- |
| 0 | 0 0 0 | Write-Back | Write-Back |
| 1 | 0 0 1 | Write-Through | Write-Combining |
| 2 | 0 1 0 | Uncached Minus | Uncached Minus |
| 3 | 0 1 1 | Uncached | Uncached |
| 4 bis 7 | 1 … | wie 0 bis 3 | wie 0 bis 3 |

Die 2-MiB-Seiten der Identitätsabbildung tragen keines der drei Bits und
bleiben Write-Back, die MTRRs entscheiden. Der lokale APIC behält PCD und
PWT (Eintrag 3).

## Der Start

```
paging_init                    die Identitätsabbildung in 2-MiB-Seiten
arch_boot_firmware
  mmu_pat_init                 IA32_PAT = MMU_PAT auf dem ersten Kern
  paging_map_screen(info)      die 4-KiB-Seiten des Bildschirmspeichers mit PWT
    "kernel: framebuffer write-combining"
  acpi_init
paging_harden                  NX an, Daten nicht ausführbar
arch_boot_cores
  core_start (jeder Kern)      IA32_GS_BASE, mmu_pat_init, IDT, APIC
```

`paging_map_screen` blendet `fb_pitch × fb_height` Bytes ab `fb_addr` mit
`map_page` ein, das eine 2-MiB-Seite teilt und jede Seite aus dem TLB
wirft. Es lehnt einen fehlenden Bildschirmspeicher ab, ebenso einen ohne
32-Bit-Pixel, einen, der über 4 GiB reicht, und einen im nutzbaren RAM.

## Tests

- `paging_test` 101: ein Bildschirmspeicher von 1280×1024 bei
  `0xE0000000` wird eingeblendet.
- 102: seine erste und letzte 4-KiB-Seite tragen `PAGE_WRITE_THROUGH`;
  die Seite danach in der geteilten 2-MiB-Seite, die nächste 2-MiB-Seite
  und die davor behalten ihre Einträge.
- 103: ein Bildschirmspeicher im RAM, einer über 4 GiB und einer mit
  24-Bit-Pixeln werden abgelehnt.
- Der Kernsatz (`memory-test`, `cores-test`, `smp-test`, `sched-test`,
  `reboot-test`), da sich der Start und der Start jedes Kerns änderten.
- Auf dem Lenovo: die Bildrate und die `flush`-Zeit von TamX Puck in
  seinem Log und die längste Poll-Lücke von `snd`, während sein Fenster
  bewegt wird.
