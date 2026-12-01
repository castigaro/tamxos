# M50 – Speicher anfragen

ADR 0065 legt die Form fest; diese Seite enthält die Einzelheiten. Version 0.26.0, die Seitentabellen 0.26.1.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/proc.tmxl` | `ProcGrant`, `ProcMemInfo`, `Process.heap`, `proc_mem_avail`, `proc_map_keep`, `proc_heap_map`, `proc_sys_reserve`, `proc_sys_shrink`, `proc_meminfo`, `proc_memory_level`, `PROC_SYS_RESERVE` bis `PROC_SYS_MEMINFO` (39 bis 42), `PROC_EV_MEMORY` (11), die `.saving`-Datei des Streams (`proc_stream_tmp`, `Process.stream_direct`) |
| `kernel/memory.tmxl` | `mem_keep`, `mem_slots`, `mem_cores`, `mem_level_hook`, die Stufe in `mem_poll` |
| `kernel/fs.tmxl` | `fs_replace` |
| `kernel/main.tmxl` | `mem_slots`, `mem_level_hook`, `mem_cores`; `lib/alloc.tmxl` eingebettet |
| `lib/sys.tmxl` | `Grant`, `MemInfo`, `MEM_GREEN` bis `MEM_BLACK`, `EV_MEMORY`, `sys_reserve`, `sys_grow`, `sys_shrink`, `sys_meminfo`, `sys_replace`, `sys_save` |
| `lib/alloc.tmxl` | `Alloc`, `alloc_init`, `alloc_take`, `alloc_give`, `alloc_free` |
| `lib/ui/widgets.tmxl` | `ui_put_size`, `ui_dialog_memory` |
| `programs/view/main.tmxl` | `view_take`: der Bereich für die Datei vor dem Lesen, der Dialog bei einer Absage |
| `programs/grow.tmxl` | das Testprogramm: Speicher in Schritten bis zu einer Absage |

## Der Heap

```
[base, base + heap)          das Abbild: Text, Blobs, Daten, bss, Schutz
[base + heap, base + low)    der Heap: die Bereiche von reserve und grow
[base + low, top - high - 4096)   frei für den Heap
[top - high - 4096, top - high)   eine Seite, die frei bleibt
[top - high, top)            der Stack
```

`heap` sind die Bytes des Abbilds auf eine Seite aufgerundet, `blob +
bss + RUN_GUARD`. `low` ist das Ende des Heaps.

## Die Dienste

| Dienst | Argumente | Antwort |
| --- | --- | --- |
| 39 reserve | `p` die Zusage, `b` Bytes | die Zusage: `granted(base + low)`, `low` um `b` auf eine Seite aufgerundet verschoben, oder `refused(may)` |
| 40 grow | `p` die Zusage mit dem Bereich, `b` Bytes | `granted(Bereich)`, der Heap endet beim Bereich plus `b` aufgerundet, oder `refused(may)` ohne Änderung |
| 41 shrink | `p` der Anfang eines Bereichs | 0, der Heap endet bei `p`; `SYS_FAIL` außerhalb des Heaps |
| 42 meminfo | `p` die `MemInfo` | 0 |

`may` ist `proc_mem_avail(admin)`, begrenzt durch den Platz bis zur
freien Seite des Stacks. Eine Größe 0, eine Größe über dem Fenster und
ein grow ab einer Adresse, die keine Seite des Heaps ist, antworten
`refused(0)` mit `SYS_E_ARG`. Ein zugesagter Bereich ist genullt
(`mem.set`, nachdem die Rahmen eingeblendet sind). Beide Unions haben
das Tag bei Offset 0 (0 für `granted`, 1 für `refused`) und die Nutzlast
bei 8.

`proc_mem_avail_frames(admin)` sind die Bytes der freien Rahmen über
`mem_keep(admin)`: `R`, der Teil des Kernels plus der Anteil der Admins,
für einen normalen Benutzer, der Teil des Kernels für einen Admin.
Während ein Programm lädt, lässt `proc_map_keep` `proc_map_fresh` an
derselben Linie anhalten, so dass das Laden mit `PROC_START_MEM` endet.

## Seitentabellen

`proc_win_free`, das läuft, wenn ein Fenster ganz zurückgeht (ein
beendeter Prozess in `proc_reap`, `run` nach jedem Lauf), ruft
`paging_release(base, base + size)`: Ein Fenster besteht aus ganzen
Einträgen von 1 GiB im PDPT, also werden alle Seitenverzeichnisse und
Seitentabellen darunter freigegeben und die Einträge geleert, und der
erste Kern lädt `cr3` neu; die anderen Kerne laden es vor ihrem nächsten
Programm neu. Ein Heap, der schrumpft, behält die Tabellen, sie sind
also durch das begrenzt, was lebende Fenster einmal eingeblendet hatten.

## Druck

`mem_poll` rechnet die Reserve in jeder Runde der Hauptschleife aus;
weicht die Stufe von der vorigen ab, gibt `mem_level_hook`
(`proc_memory_level`) jedem laufenden Programm `EV_MEMORY` mit der Stufe
in `a` und dem, was ein normaler Benutzer nehmen darf, in `b`. Die
Stufen wie in M47: grün über `2R`, gelb über `R`, rot über dem Teil des
Kernels, schwarz darunter. Der Boden zählt 64 KiB für jeden der
`mem_slots` Prozessplätze, beim Start aus der Tabelle gesetzt.

## Sicheres Speichern

`fs_replace(old, new)` in einem Aufruf des Dateisystems: Beide Dateien
müssen als Dateien bestehen (ein fehlendes `new` ist ein einfaches
Umbenennen); der Verzeichniseintrag von `new` geht, `old` wird zu `new`
umbenannt und übernimmt Besitzer und Modus von `new`, und der Punkt der
Transaktion schreibt das fest; danach werden die alten Blöcke und der
Inode von `new` schrittweise freigegeben. Der Dienst rename mit `b` 1
ist das Ersetzen; auf `/boot` entfernt er und benennt um.

Ein Stream auf TamFS schreibt `<Pfad>.saving`. Sein Ende mit keep kürzt
sie auf die geschriebenen Bytes und ersetzt `<Pfad>` durch sie; ein
Fehler entfernt sie und behält den ersten Fehler. Sein Ende ohne keep
entfernt sie, die alte Datei bleibt also. Lässt sich `<Pfad>.saving`
wegen der Rechte oder des Namens nicht anlegen, schreibt der Stream wie
bisher `<Pfad>` an Ort und Stelle (`stream_direct`). Ein Programm, das
während eines Streams endet, hinterlässt `<Pfad>.saving`.

## Tests

- `proc_test` 37: ein verworfener Stream behält die Datei auch auf
  TamFS; 44: das Programm `t/mem.tmxl` mit `proc_mem_avail` bei 64 KiB:
  reserve, grow an Ort und Stelle, eine Absage für 200000 Bytes mit
  65536, `meminfo`, shrink, eine Größe 0, ein reserve, das die
  zurückgegebene Seite genullt wieder nimmt, und `EV_MEMORY` nach
  `proc_memory_level(MEM_YELLOW)`; 45: `sys_save` zweimal über eine Datei
  mit Modus 52.
- `alloc_test`: Blöcke, eine Absage mit dem größten freien Block, ein
  Verschmelzen, das Nullen.
- `ui_test` 17: die Zeilen des Dialogs.
- `memory_test` 16: der Boden mit 4096 Plätzen.
- `paging_test` 95 bis 97: ein Verzeichnis und zwei Tabellen der oberen
  Hälfte nach ihren Seiten zurückgegeben und wieder eingeblendet.
- `scripts/reserve-test.ps1` auf `tamxos-next`: ein Wachser je Kern in
  der Größe der Instanz und mit 2 GiB und zwei Kernen; jeder Wachser
  abgewiesen, was sie bekamen gegen das, was Admins nehmen konnten, eine
  neue SSH-Anmeldung und die Shell antworten, `mem` bei rot oder gelb
  ohne Rest für normale Benutzer, die Wachser auf den Kernen, und der
  Speicher nach `kill` zurück.
- `scripts/apps-test.ps1` 6: der Betrachter bekommt den Speicher für
  eine Datei nicht, solange `grow.tmxl` von tam den Rest hält, und zeigt
  die Datei nach dem kill.

## Hinweise aus späteren Runden

- Die Union `Grant` des Programms hält zuerst `granted : @u8` und dann
  `refused : u64`; `ProcGrant` im Kernel hat dasselbe Layout. Der Zeiger
  wird nur über `match` gelesen: Das leistet der Prüfer, ein
  Sprachmerkmal kam dafür nicht hinzu.
- `mem_slots` und `mem_cores` werden in `kmain` gesetzt.
