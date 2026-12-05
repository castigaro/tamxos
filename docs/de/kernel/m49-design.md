*Deutsche Fassung von [docs/kernel/m49-design.md](../../kernel/m49-design.md); das englische Original ist maßgeblich.*

# M49 – Ein Fenster pro Programm

ADR 0064 legt die Form fest; diese Seite enthält die Einzelheiten. Version 0.25.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/proc.tmxl` | `procs` (`@Process`), `proc_slots`, `WinUse`, `proc_wins`, `proc_window_of`, `proc_window_at`, `proc_map_fresh`, `proc_unmap`, `proc_win_ensure`, `proc_win_ready`, `proc_win_free`, `proc_reap`, `proc_run_release`, `proc_run_mapped`, `Process.low` und `high`, `PROC_START_MEM` |
| `kernel/tamxl/run.tmxl` | die Hooks `run_ensure`, `run_after_load`, `run_release`, `run_mapped`; `run_page_text`, `run_no_memory`; die Verdopplungsschleife von `run_load_into` |
| `kernel/tamxl/gen.tmxl` | `gen_page_text`, `gen_out_full` |
| `kernel/arch/x86/tss.tmxl` | `Tss`, `tss_init`, `tss_unbusy`, `tss_load` |
| `kernel/smp.tmxl` | `core_tss`, `core_ltr`, `core_flush` (seit M85c `arch_tlb_flush` in `kernel/arch/x86/mmu.tmxl`), IST-Einträge in der IDT der Kerne |
| `kernel/paging.tmxl` | `PAGE_GLOBAL`, `paging_set_pge` (seit M85c `arch_mmu_global_on` in `kernel/arch/x86/mmu.tmxl`), `paging_flush_global` (seit M85c `arch_tlb_flush_global`) |
| `kernel/main.tmxl` | die Plätze und die Fenstergröße, `tss_init` vor `smp_init` |
| `kernel/shell.tmxl` | `ps` zeigt den abgebildeten Speicher, jenseits von 999999 KiB in MiB |

## Ein Fenster

```
proc_window_of(i) = 0xFFFF800000000000 + i * size
[base, base + low)          Blob: Text (nur lesbar, ausführbar), Blobs, Daten; bss; Guard
[base + low, top - high)    nichts abgebildet
[top - high, top)           Stack, 1 MiB
top = base + size           sys_high; die Rücksprungadresse liegt bei top - 8
```

Die Plätze: `usable / 32 MiB`, mindestens 16, höchstens 4096, und nicht
mehr, als mit einem Fenster für `run` unter `0xFFFF800000000000 + 128 TiB`
passen. Die Größe: 1 GiB, verdoppelt, solange es unter dem RAM liegt,
höchstens 512 GiB.

## Ein Laden

1. `proc_start_as` nimmt einen Platz, gibt zurück, was ein früherer Prozess
   hinterließ, und ruft `run_load_into` mit gesetztem `run_page_text` auf.
2. `run_load_into` bittet `run_ensure` um 4 MiB (`RUN_OUT_FIRST`) und
   erzeugt hinein; meldet der Generator `gen_out_full`, bittet es um das
   Doppelte und erzeugt erneut, bis zur Fenstergröße.
3. Sind Blob und bss bekannt, bildet `run_ensure` Blob + bss + Guard ab;
   ein Fenster, das keine Frames mehr bekommt, beendet das Laden mit
   `run_no_memory` (`PROC_START_MEM`).
4. `run_after_load` (`proc_win_ready`) gibt den Rest der 4 MiB frei, bildet
   den Stack ab und macht die Textseiten ausführbar und nur lesbar, dann
   lädt es `cr3` neu.

`test` (ohne Einschränkung) geht einen anderen Weg: `run_load` bittet
`run_test_take` (`proc_test_take`) um 256, 128 oder 64 MiB Frames am Stück
auf der Identitätsabbildung, ausführbar gemacht, lädt einmal hinein und
setzt nach dem Lauf das Run-Fenster wieder ein (`run_test_end`;
`proc_test_give` setzt NX wieder und gibt die Frames frei). Kernel-Tests wie
`pmm_test` und `paging_test` halten ihre Statics für physischen Speicher,
und `run_test` oder `proc_test` führen Code aus, den sie in ihren Statics
erzeugen.

`proc_win_ensure` und `proc_win_ready` finden ihr Fenster an der Adresse,
die sie bekommen, sodass dieselben Hooks dem Run-Fenster dienen, das
`run_load` und das Ende von `run_start` über `run_release` zurückgeben.

## Fehler

| Was | Wie es endet |
| --- | --- |
| ein Schreiben in den Code | `#PF`, das Programm endet mit `fault` |
| ein Lesen oder Schreiben im Loch | `#PF`, das Programm endet mit `fault` |
| ein Stack unter seinem 1 MiB | `#PF` auf IST 1, das Programm endet mit `fault` |
| eine Adresse außerhalb des Fensters | die Bereichsprüfung, `bounds` |
| ein Dienst mit einem Zeiger ins Loch | der Dienst lehnt ihn ab |

`tss_init(cpus)` legt die drei Einträge der GDT und einen TSS-Deskriptor je
Kern (Selektor `0x18 + 16 * k`) in Frames, dahinter zwei Stacks zu 16 KiB je
Kern, lädt das TSS des ersten Kerns und setzt IST 1 für Vektor 14 und IST 2
für Vektor 8; `core_start` lädt das TSS seines Kerns, und ein Neustart
löscht vorher das Busy-Bit (`tss_unbusy`).

## Tests

- `proc_test`: acht nicht abgebildete Fenster zu 256 KiB und ein neuntes für
  `run`.
- `desktop_test`: eine eigene Prozesstabelle.
- `paging_test`: das Global-Bit auf der Identitätsabbildung.
- `scripts/windows-test.ps1` auf `tamxos-next`: 100 MiB Statics mit `mem` und
  `ps`, das Schreiben in den Code, der Stack-Überlauf, das Lesen aus einem
  Loch, der Dienst mit einem Zeiger ins Loch, zwölf Prozesse zugleich und
  der zurückkehrende Speicher.

## Hinweise aus späteren Runden

- Regel: Dienste prüfen Zeiger mit `proc_range_ok` gegen `Process.low`
  und `high`, nie gegen das ganze Fenster.
- `gen_page_text` beendet den Text auf einer Seite; der Seed setzt es
  nie, daher bleiben die Bytes des Kernels und die von `gen_test`.
- Das Fenster eines beendeten Prozesses geht in `proc_reap` zurück,
  nicht in `proc_end`, da `sys_exit` ein Programm auf dessen eigenem
  Stack beendet; seit 0.26.1 gehen auch die Seitentabellen unter dem
  Fenster zurück (`paging_release`).
- Die Identitätsabbildung des Kernels ist global, daher nutzen
  Flag-Änderungen an Kernel-Seiten `paging_flush_global`, und ein Kern
  lädt `cr3` vor jedem Programm, das er übernimmt, neu.
- Der Dateiname eines Index-Fehlers wird herauskopiert
  (`run_index_keep`), bevor das Fenster zurückgeht.
- Host-Tests übergeben `paged` als false und Fenster in einem statischen
  Bereich.
