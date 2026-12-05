# M54 – Seiten bei Bedarf

ADR 0074 legt die Form fest; diese Seite hält die Einzelheiten. Version
0.35.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/winmap.tmxl` | die Domain `win`: `WinHeap`, `win_setup`, `win_fresh`, `win_drop`, `win_grow`, `win_cut`, `win_clear`, `win_fill`, `win_pin`, ein eigener Gang durch die Tabellen (`win_step`, `win_leaf`) |
| `kernel/domain.tmxl` | `domain win after mem`; `fs` und `compile` nach `win` |
| `kernel/pmm.tmxl` | `pmm_promised`, `pmm_promise`, `pmm_unpromise`, `pmm_alloc_promised_as`, `pmm_pick`, `pmm_pick_high`; die freien Frames abzüglich der versprochenen |
| `kernel/proc.tmxl` | `PROC_WHY_PAGE` (11), `proc_page_fault`, `proc_save_frame` (seit M85c über `arch_ctx_save`), `proc_heap_map` und `proc_sys_shrink` über `win`, `proc_range_ok` heftet fest, `Process.pins`, `proc_serve`, `proc_bsp_pages` |
| `kernel/smp.tmxl` | `core_trap` gibt einen Seitenfehler mit den Registern zurück, `core_run` füllt ihn (`core_page`), `Core.pages` |
| `kernel/main.tmxl` | die Heap-Records aus `smp_room`, `win_setup` nach `proc_init` |
| `kernel/shell.tmxl` | `cores` zeigt `pages N` |
| `programs/touch.tmxl` | das Testprogramm |

## Verbuchen

```
reserve(bytes)       proc_heap_map: win_grow(i, base + heap, base + goal)
                     pmm_promise(pages + pages / 512 + 2), nichts gemappt
erster Zugriff       #PF, Fehlerbit 0 frei, rip im Fenster
                     -> Register gesichert, PROC_WHY_PAGE, die Adresse
                     -> win_fill(base, addr): 16 Seiten der ausgerichteten 64 KiB,
                        die in [lo, hi) liegen, je ein genullter Frame aus dem Versprechen
                     -> der Befehl läuft noch einmal
shrink(at)           win_cut(i, at): die Seiten ab at zurück, das Versprechen
                     auf das gekürzt, was der Rest brauchen kann
Ende des Programms   proc_win_free: win_clear(i) gibt das Versprechen zurück,
                     Seiten und Tabellen des Fensters gehen wie bisher zurück
```

Ein versprochener Frame zählt sofort nicht mehr zu den freien:
`pmm_free_frames` ist `nfree - promised`, sodass `mem`, die Stufen und
das, was ein Programm nehmen darf, einen verbuchten Bereich als belegt
sehen. `pmm_alloc_as`, die Frames über 4 GiB und Folgen von Frames
lehnen ab, solange nur versprochene Frames übrig sind; nur
`pmm_alloc_promised_as` nimmt sie und macht dabei aus einem Versprechen
einen Frame. `pmm_take` nullt jeden Frame, eine gefüllte Seite braucht
also keine eigene Arbeit.

`WinHeap` je Fenster: `lo` und `hi` (der verbuchte Bereich als
Adressen), `promised` (die ihm noch versprochenen Frames, Seiten und
Tabellen), `present` (seine jetzt gemappten Seiten) und `filled` (die
seit dem Start beim ersten Zugriff gefüllten Seiten). Ein Frame für eine
Seitentabelle kommt zuerst aus dem Versprechen des Fensters, dann aus
den freien Frames.

## Die Domain win

Die Tabellen unter den Fenstern werden nur in `win` geändert: beim Laden
auf dem ersten Kern (`proc_win_ensure`, `proc_win_ready` über
`proc_map_fresh`/`proc_unmap`), für Thread-Stacks, `reserve`, `shrink`,
das Ende eines Programms und das Füllen auf jedem Kern. `win_setup` legt
beim Start die PDPTs über allen Fenstern an, sodass ein Füllen nur unter
den eigenen 1-GiB-Einträgen eines Fensters schreibt und weder
`paging_root` noch die anderen Statics von `paging.tmxl` braucht; es
geht über die Identitätsabbildung durch die Tabellen. `paging_flags`
(der Text beim Laden) und `paging_release` (ein zurückgegebenes Fenster)
laufen weiter über `paging.tmxl`, auf Fenstern, in denen nichts läuft.

`win` kommt nach `mem` und vor `fs` und `compile`: Ein Dateidienst auf
einem Kern prüft seine Bereiche in `fs`, und die Lade-Hooks des
Compilers mappen in `compile`.

## Der Fehler

| Wo | Was |
| --- | --- |
| erster Kern | `proc_recover`: Vektor 14 mit freiem Fehlerbit 0 und `rip` im Fenster ruft `proc_page_fault(f, cr2)`, das den Frame als Kontext sichert und mit `PROC_WHY_PAGE` zurückkehrt; `proc_after` ruft `win_fill` und macht den Eintrag bereit oder macht daraus `PROC_WHY_FAULT` |
| andere Kerne | `core_trap`: dieselbe Prüfung, `core_save` (seit M85c über `arch_ctx_save`), `c.fault_addr`, `core_unwind(PROC_WHY_PAGE)`; `core_run` ruft `core_page` und setzt die Scheibe fort oder gibt den Eintrag als Seitenfehler zurück, den der erste Kern noch einmal versucht und dann beendet |

Ein Fehler auf einer vorhandenen Seite (Fehlerbit 0 gesetzt), außerhalb
des verbuchten Heaps oder im Kernelcode ist, was er vorher war. Die
Register gehen genau so zurück, wie sie beim Fehler waren, sodass der
fehlgeschlagene Befehl noch einmal läuft.

## Festheften

`proc_range_ok` ist die Prüfung, die jeder Dienst macht, bevor er
Programmspeicher berührt. Für einen Bereich, der in den Heap reicht,
ruft sie `win_pin(base, addr, len)`, das jede fehlende Seite des
Bereichs im verbuchten Heap füllt; einen Bereich, den es nicht füllen
kann, lehnt sie ab. `proc_service` und `proc_core_service` zählen
`Process.pins` des Programms für den ganzen Dienst um eins hoch und bei
der Antwort wieder herunter; `proc_end` eines Programms setzt den Zähler
zurück, da ein blockierter Dienst eines beendeten Programms nie
antwortet, und `proc_reap` gibt ein Fenster erst bei 0 zurück. Die Pixel
eines Programms prüfen `sys_window` und `sys_resizable`, der Desktop
liest also nur gefüllte Seiten.

## Zahlen auf `tamxos-next`

| Was | Zeit |
| --- | --- |
| `reserve` von 1 GiB | 0 ms (vorher: jede Seite gemappt und genullt) |
| 64 MiB Seite für Seite berührt | 20 ms, 1024 Füllungen zu 64 KiB |
| die Frames einer Verbuchung | sofort zurückgehalten, Seite für Seite genommen |

## Tests

- `kernel/tests/winmap_test.tmxl`: ein pmm über einem statischen
  Bereich, der Baum seiner Frames als Tabellen (`win_setup` mit `live`
  false, das `invlpg` auslässt); eine Verbuchung
  verspricht und mappt nichts; eine zu große wird abgelehnt; ein Füllen
  nimmt 16 Seiten und zwei Tabellen aus dem Versprechen, beschreibbar
  und nicht ausführbar, genullt; noch einmal, außerhalb des Heaps und in
  einem anderen Fenster nichts; das Ende des Heaps begrenzt ein Füllen;
  ein Festheften füllt nur seinen Bereich; Kürzen und erneutes Wachsen;
  Freigeben; mit allen Frames versprochen wird eine gewöhnliche
  Anforderung abgelehnt, während der Heap seine Seiten weiter bekommt;
  frische Frames hören bei dem auf, was sie frei lassen müssen.
- `kernel/tests/proc_test.tmxl` Abschnitt 53: die Verbuchung eines
  Programms, ein Seitenfehler über `proc_page_fault` mit einem Frame
  (`cr2` zu lesen löst auf dem Host einen Fehler aus, darum reicht der
  Test die Adresse herein), der
  gesicherte Kontext, das Füllen in `proc_after`, ein festgehefteter
  Bereich, ein Fehler hinter dem Heap, der das Programm mit `#PF`
  beendet, das Versprechen nach `proc_reap` zurück.
- `scripts/pages-test.ps1` (`tamxos-next`): `touch 256 100` (die
  Verbuchung sofort, der freie Speicher 256 MiB kleiner, acht weit
  auseinanderliegende Seiten, 64 MiB Seite für Seite, 100 Lesevorgänge in
  frische Seiten, nach `shrink` alles zurück), viermal `touch 128 400`
  zugleich, während `par spin 4` fünfmal gestartet und beendet wird (kein
  Kern hält an, die Kerne füllen selbst Seiten), `touch beyond` endet mit
  `fault: #PF`, und der Speicher ist wieder da.
