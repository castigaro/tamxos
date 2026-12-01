*Deutsche Fassung von [docs/kernel/m47-design.md](../../kernel/m47-design.md); das englische Original ist maßgeblich.*

# M47 – Speicher, der skaliert

ADR 0062 legt die Form fest; diese Seite enthält die Einzelheiten. Version 0.23.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `boot/stage2.asm` | die E820-Karte bei `0x20000` (`E820_SEG`, `E820_MAX` 2730), `map_addr` und `map_count` |
| `boot/uefi.asm` | `convert` lässt die BootInfo auf seinen Arbeitsbereich zeigen; `drop_entry` entfällt |
| `kernel/boot_info.tmxl` | `map_addr`, `map_count`, `boot_map_count`, `boot_map_at` |
| `kernel/efimap.tmxl` | `efimap_convert` behält jeden Eintrag; `efimap_drop` entfällt |
| `kernel/pmm.tmxl` | die Frame-Tabelle, Gruppen, Besitzer, die Spitze, `pmm_place`, `pmm_table_size` |
| `kernel/paging.tmxl` | `paging_init(info)`, `paging_map_high` mit 1-GiB-Seiten, `paging_split_giant`, `paging_pdpt_of` |
| `kernel/memory.tmxl` | `MemReserve`, `mem_floor`, `mem_admin`, `mem_reserve`, `mem_load`, `mem_poll` |
| `kernel/shell.tmxl` | `mem`, die Speicherzeile von `top` |
| `docker/run-qemu.sh` | `/data/machine` mit `<Speicher> <Kerne>` für einen Start |

## Die Frame-Tabelle

```
Bitmap:   frames / 8 Bytes, ein gesetztes Bit ist ein belegter Frame
Gruppen:  frames / 512 u16, die freien Frames jeder Gruppe von 512
```

`frames` zählt ab `pmm_base` (auf Hardware 0) bis zum höchsten nutzbaren
Ende unter `PMM_LIMIT` (`0x7F0000000000`), auf eine Gruppe gerundet.
`pmm_set_used` und `pmm_set_free` halten die Gruppenzähler mit;
`pmm_scan` liefert die erste Gruppe mit einem freien Frame, `pmm_take`
den ersten freien Frame darin. `pmm_find_run` überspringt volle Gruppen
und volle Bytes ganz.

`pmm_place` nimmt den ersten nutzbaren Bereich unter 4 GiB, nicht
unterhalb von 1 MiB, verschoben hinter das Kernel-Image und die eigenen
Seiten der Karte. `pmm_init` reserviert das untere MiB, den Kernel, die
Karte und die Tabelle für den Besitzer `boot`; nicht nutzbare Bereiche
verlassen die Summe. Passt kein Platz, fällt der Bereich weg, der am
oberen Ende endet, und das nächst niedrigere Ende wird die Obergrenze;
seine Bytes zählen in `pmm_ignored_bytes`.

| Maschine | Tabelle |
| --- | --- |
| 2 GiB | 68 KiB |
| 3 GiB auf q35 (Obergrenze 5 GiB) | 168 KiB |
| 12 GiB auf q35 (Obergrenze 14 GiB) | 464 KiB |
| 1 TiB oberhalb von 4 GiB | 33 MiB |

## Besitzer und die Spitze

| Besitzer | Frames von |
| --- | --- |
| `PMM_OWN_BOOT` | dem unteren MiB, dem Kernel-Image, der Speicherkarte, der Tabelle |
| `PMM_OWN_TABLE` | Seitentabellen (`pmm_alloc_table`, Vorgabe von Paging) |
| `PMM_OWN_KERNEL` | Kern-Stacks, ext4-Arbeitspuffern, Selbsttests (`pmm_alloc`) |
| `PMM_OWN_DMA` | xHCI-Ringen (`pmm_alloc_dma`) |
| `PMM_OWN_CACHE` | Caches, ab M56 |
| `PMM_OWN_COMPILE` | dem Arbeitsspeicher des Compilers, später |
| `PMM_OWN_PROGRAM` | heute dem Run-Bereich, ab M49 den Programmfenstern |

`pmm_peak` ist die größte Summe aus Tabellen-, Kernel-, DMA- und
Compiler-Frames, die gleichzeitig vorkam. Unter UEFI meldet der Loader
den Bereich des Kernels als reserviert, das Image gehört dort also nicht
zur nutzbaren Summe; `mem` nennt das Image aus `pmm_kernel_lo` und
`pmm_kernel_hi`.

## Die Identitätsabbildung

Die unteren 4 GiB behalten ihre vier Seitenverzeichnisse mit 2-MiB-Seiten,
die die MMIO-Abbildungen aufteilen. Für jeden nutzbaren Bereich oberhalb
von 4 GiB legt `paging_map_high` bei Bedarf eine PDPT je PML4-Eintrag an
und bildet ein GiB mit einem Eintrag ab, wenn `paging_giant` (CPUID
0x80000001, EDX Bit 26) gesetzt ist, der Bereich es ganz abdeckt und der
Eintrag leer ist; alles andere bekommt 2-MiB-Seiten. `paging_find_pt`
teilt eine 1-GiB-Seite auf dem Weg nach unten (`paging_split_giant`),
`paging_flags` ändert eine ganze an Ort und Stelle und teilt eine
teilweise abgedeckte.

## Die Reserve

```
floor  = 16 MiB + 512 KiB × Kerne + usable / 512 + 8 × 64 KiB + clamp(usable / 100, 4 MiB, 1 GiB)
kernel = max(floor, 1,25 × max(peak, 0,9 × gespeicherte Spitze))
admins = max(32 MiB, usable / 256)
total  = kernel + admins
```

| Stufe | Freier Speicher |
| --- | --- |
| green | mindestens `2 × total` |
| yellow | mindestens `total` |
| red | mindestens `kernel`: normale Nutzer bekommen nichts mehr |
| black | unter `kernel`: nur der Kernel bekommt Speicher |

`mem_for_programs` ist, was über `total` übrig ist, für einen Admin über
`kernel`. `mem_load` läuft in `kmain` und in `kernel_after_unlock` neben
`hostname_load`; `mem_poll` läuft in der Hauptschleife und schreibt
`/etc/memhwm` (KiB dezimal, dem System gehörend) höchstens alle 6000
Ticks, wenn sich die Spitze um ein MiB bewegt hat.

## Tests

- `pmm_test`: eine Arena von 12 Frames; eine Teilung bei Frame 512 mit
  Frames darunter und darüber; eine Karte bis 129 GiB, nur gezählt; 300
  Einträge über `map_addr`; Größe und Platz der Tabelle für ein Terabyte;
  eine Tabelle, die nicht passt.
- `paging_test`: die alten Prüfungen mit vorgegebener Frame-Tabelle;
  1-GiB-Seiten für ein Terabyte, ein ganzes GiB an Ort und Stelle
  geändert, Teile aufgeteilt, eine 4-KiB-Abbildung in einer 1-GiB-Seite.
- `memory_test`: der Grundwert für 256 MiB, 2 GiB und ein Terabyte, der
  Admin-Anteil, die gelernte Spitze, die vier Stufen, die Zahl der Datei.
- `efimap_test` 6 und 7: vierzig und dreihundert Einträge bleiben alle.
- `shell_test` 16: `mem` auf dem Host.
- Seed: `uefi_loader_converts_the_memory_map` liest die Einträge über
  `map_addr`.
- `scripts/memory-test.ps1` auf `tamxos-next`: 2 GiB mit einem Kern,
  12 GiB mit vier, 2 GiB mit zwei über SeaBIOS, dann die eigene Größe der
  Instanz; die Bootzeile der Frame-Tabelle, der Selbsttest, `mem` gegen
  die Formel und `top`.

## Hinweise aus späteren Runden

- Regel: Die Speicherkarte nur über `boot_map_count` und `boot_map_at`
  lesen (`map_addr` und `map_count` der BootInfo bei den Offsets 984 und
  992). `pmm` hält die Seiten der Karte reserviert, da `paging_harden`,
  `efirt_set` und `smp_note_page` sie später lesen.
- Regel: Jede Allokation nennt einen Besitzer (`pmm_alloc_as`,
  `pmm_free_as`, `pmm_alloc_table`, `pmm_alloc_dma`; `pmm_alloc` ist die
  des Kernels), und eine Freigabe nennt denselben Besitzer.
- Regel: Code, der Seitentabellen durchläuft, muss mit einem großen
  PDPT-Eintrag rechnen und ihn über `paging_split_giant` teilen.
- Host-Tests geben `pmm` über `pmm_table_given` einen Puffer für seine
  Tabelle, und `pmm_split` muss ein Vielfaches von 512 sein.
