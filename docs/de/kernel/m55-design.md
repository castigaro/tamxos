# M55 – Auslagerung

ADR 0076 legt die Form fest; diese Seite hält die Einzelheiten. Version
0.37.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/swap.tmxl` | in `fs`: die Datei `/var/swap`, ihre Extents, der Schlüssel, `swap_write`/`swap_read`, `swap_page_in`, `swap_evict`, die Einstellung in `/etc/swap`, die Größenregeln (`swap_target`), `swap_start_fs`, `swap_stop_fs`, `swap_boot`, `swap_switch`, `swap_info` |
| `kernel/winmap.tmxl` | in `win`: ausgelagerte Einträge (`WIN_SWAPPED`), die Slot-Tabelle (`WinSlot`, `win_slot_dir`), die Uhr (`win_victim`), `win_swap_out`, `win_slot_of`, `win_swap_in`, `win_keep`, `win_pin_at`; Füllungen antworten `WIN_IN_SLOT` und `WIN_NO_FRAME` |
| `kernel/pmm.tmxl` | `pmm_backing` (die freien Slots als Raum für Versprechen), `pmm_stalled`, `pmm_frames_left`, `pmm_pick_as`, `pmm_backing_give`/`take`/`drop`, `pmm_stall` |
| `kernel/fs.tmxl` | `fs_hold` (der Schutz), `fs_place` (Blöcke ohne Daten), `fs_extents_of`, `fs_block_sector` |
| `kernel/crypt.tmxl` | `crypt_below_read`/`crypt_below_write`: Sektoren unterhalb des Volumes |
| `kernel/proc.tmxl` | `PROC_PAGE` (7), `proc_page_fill`, `proc_pin` und `proc_range_ok_fs`, `proc_block_now`, `proc_swap_poll`, `proc_swap_victim`, `proc_swap_idle`, `proc_swap_window`, `proc_keep_pixels` |
| `kernel/smp.tmxl` | `core_page` über `proc_page_fill` |
| `kernel/shell.tmxl` | `swap`, eine Zeile `swap` in `mem`, `page` in `ps`, `encrypt` abgelehnt, solange die Auslagerung an ist |
| `kernel/main.tmxl` | `swap_boot` nach den Einhängungen, auch nach dem Entsperren über SSH |
| `programs/fill.tmxl` | das Testprogramm |

## Die Datei

`swap_start_fs` rechnet die Blöcke aus (`swap_target`), gibt `/var/swap`
mit `fs_place` genau so viele, das sie über `fs_bmap_alloc` in einer
Transaktion mit einem Commit-Punkt alle 4096 Blöcke nimmt und keine Daten
schreibt, und liest ihre Extents zurück (höchstens 349). Jeder Extent muss
an den vorigen anschließen und im Datenbereich liegen, sonst bleibt die
Auslagerung aus. Slot `s` ist Dateiblock `s`, bei Sektor `fs_base + 8 ×
(start + s − logical)` seines Extents; `swap_sector_of` findet ihn durch
binäre Suche. `fs_hold(ino)` lässt `fs_file_for_write`, `fs_delete_at`,
`fs_rename_at` und `fs_replace` diesen Inode mit `FS_E_DENIED` ablehnen.

| Regel | Wert |
| --- | --- |
| ohne `/etc/swap` | halber RAM, 512 MiB bis 8 GiB; keine auf einem Volume unter 16 GiB |
| `/etc/swap` mit einer Größe | diese Größe, höchstens 8 GiB, auch auf einem kleinen Volume |
| immer | höchstens ein Viertel der freien Blöcke plus der eigenen der Datei; keine unter 256 Blöcken, auf einer USB-Wurzel oder einem Live-Stick oder mit `off` |

Ein Start ohne Auslagerung löscht die Datei, sodass `swap off` ihre Blöcke
beim nächsten Start zurückgibt.

## Eine Seite hinaus

```
Hauptschleife (erster Kern)  proc_swap_poll: Frames unter dem Anteil des Kernels an der Reserve,
                             oder ein Eintrag in PROC_PAGE
                             -> proc_swap_victim: das ruhende Programm am weitesten über seinem Grundwert
                             -> swap_evict(base, 16), in fs:
win                            win_victim: die Uhr über die Tabellen des Heaps, Zugriffsbits
                               gelöscht, eine Seite mit gelöschtem Bit und ein Slot für sie
fs                             swap_write: Zähler + 1, der Frame kopiert und versiegelt,
                               8 Sektoren unterhalb des Volumes geschrieben
win                            win_swap_out: der Eintrag wird slot << 12 | WIN_SWAPPED,
                               invlpg, Tag und Zähler behalten, der Frame frei
```

Ein Programm ruht (`proc_swap_idle`), solange keiner seiner Einträge
läuft, in einer Warteschlange steht, für einen Dateidienst fort ist oder
Speicher festheftet. Nur der erste Kern holt einen Eintrag aus
`SCHED_OWN_KERNEL`, und er ist es, der Seiten hinausnimmt; also kann
derweil kein Kern das Programm starten, und kein TLB hält seine Seiten:
Ein Kern lädt `cr3` vor jedem Programm, das er nimmt. Ein blockierender
Dienst (Schlafen, Abgeben, Warten auf ein Wort, Join, Warten auf ein
Ereignis) löst seine Festheftung, solange er wartet (`proc_block_now`);
was er danach berührt, geht über `proc_req_done`, das erneut prüft und
festheftet.

Die Uhr läuft die Einträge einer Seitentabelle nach der anderen ab und
überspringt die 2 MiB einer fehlenden Tabelle. Die Seiten von `win_keep`
(die Pixel aus `sys_window` und `sys_resizable`) lässt sie aus. Jede Runde
nimmt höchstens 64 Seiten; der Grundwert ist 256 vorhandene Seiten, 512 für
das Programm im Fokus.

## Eine Seite zurück

| Wo | Was |
| --- | --- |
| ein Fehler auf dem ersten Kern | `proc_after` → `proc_page_fill`: `win_fill` antwortet `WIN_IN_SLOT`, `swap_page_in` holt die Seite zurück, die Füllung läuft erneut |
| ein Fehler auf einem Kern | `core_page` → `proc_page_fill` gleich dort |
| eine Bereichsprüfung | `proc_range_ok` → `proc_pin` (`proc_pin_fs` in `fs`): `win_pin_at` nennt die erste Seite in einem Slot, `swap_page_in` holt sie zurück, bis der Bereich da ist |

`proc_range_ok` betritt dafür `fs`; Dienste, die schon in `fs` laufen,
prüfen deshalb mit `proc_range_ok_fs`, `proc_path_fs` und
`proc_req_done_fs`.

`swap_page_in_fs` liest Tag und Zähler des Slots (`win_slot_of`), nimmt
einen Frame, gleich was versprochen ist (`pmm_pick_as`), liest und öffnet die
Seite hinein und bildet sie mit `win_swap_in` ab, das den Slot nur
zurückgibt, wenn der Eintrag ihn noch hält. Ein falscher Tag antwortet
`SWAP_IN_BAD`, und das Programm endet mit seinem Seitenfehler. Kein Frame
(`SWAP_IN_NO_FRAME`) oder eine Füllung, die nur die untere Marke von 256
Frames findet (`WIN_NO_FRAME`), setzt den Eintrag auf `PROC_PAGE`;
`proc_swap_poll` nimmt Seiten hinaus und lässt ihn erneut versuchen.

## Das Siegel

ChaCha20-Poly1305 unter `swap_key`, 32 Bytes aus `random_bytes` bei jedem
Start; die Nonce ist der Slot als 4 Bytes und der Schreibzähler als 8, die
zugehörigen Daten der Slot als 8 Bytes. Der Tag (16 Bytes), der Zähler und
der Zustand des Slots liegen in einem `WinSlot` von 32 Bytes, 128 pro
Frame, die Frames in `win_slot_dir` (16384 davon, 8 GiB). Die Platte
bekommt nur den Geheimtext.

## Das Versprechen

| Ereignis | Freie Frames | Freie Slots | Versprochen | Raum |
| --- | --- | --- | --- | --- |
| eine Verbuchung über n | | | + n | − n |
| eine Füllung | − 1 | | − 1 | |
| eine Seite hinaus | + 1 | − 1 | | |
| eine Seite zurück | − 1 | + 1 | | |
| ein Frame des Kernels | − 1 | | | − 1 |

Der Raum, `pmm_free_frames`, sind die freien Frames plus die freien Slots
weniger die versprochenen Frames; `pmm_promise` und jede gewöhnliche
Anforderung sehen ihn, ebenso `mem` und was Programme nehmen dürfen.
`win_swap_stop` nimmt die Slots nur dann aus dem Raum, wenn keine Seite
darin liegt und die Versprechen noch passen (`pmm_backing_drop`).

## Stocken

`proc_swap_window` zählt jede Sekunde die Zeit, die Einträge in
`PROC_PAGE` warteten, und die Zeit der Lesezugriffe auf Seiten
(`proc_swap_wait_us`) gegen die Zeit, die Programme liefen
(`proc_swap_run_us`, aus dem CPU-Fenster). Über einem Zehntel stockt die
Auslagerung: `pmm_stall(true)` lässt `pmm_promise` ablehnen, was die
freien Frames nicht halten, bis eine Sekunde unter der Marke liegt.
`swap` zeigt es.

## Zahlen auf `tamxos-next`

| Was | Wert |
| --- | --- |
| die Auslagerung von `swap on 64` auf dem Volume von 59 MiB | 10 MiB, 3 oder 4 Extents |
| zwei Programme mit 2893 und 9 MiB, je vier Runden über jede Seite | etwa 15000 Seiten hinaus und zurück, kein falsches Siegel |

## Tests

- `kernel/tests/winmap_test.tmxl` Abschnitte 14 bis 21: Slots als Raum,
  die Uhr löscht ein Bit und nimmt die nächste Seite, eine Seite hinaus
  mit ihrem Frame zurück und unverändertem Raum, der Slot, den ein
  Fehler und ein Festheften nennen, der behaltene Bereich ausgelassen, eine
  Seite zurück und ein veralteter Slot abgelehnt, ein Kürzen gibt Slots
  zurück, eine Verbuchung über die Frames hinaus, ein abgelehnter Stopp und
  ein Stocken, das ablehnt.
- `kernel/tests/swap_test.tmxl`: eine RAM-Platte von 8 MiB; Größen in MiB,
  die Einstellung in `/etc/swap`, die Größenregeln, die Datei mit ihren
  Extents und ihrem Schutz, Seiten hinaus ohne Klartext auf der Platte
  und zurück mit ihrem Inhalt, ein geändertes Byte bricht das Siegel,
  Stoppen und die mit `off` zurückgegebene Datei.
- `kernel/tests/proc_test.tmxl` Abschnitte 60 und 61: ein Fehler ohne
  Frame über der unteren Marke wartet in `PROC_PAGE` und geht nach einer
  Runde weiter, und ein Stocken lehnt eine Verbuchung ab, die die Slots
  braucht. Host-Tests setzen die untere Marke `win_low` klein.
- `scripts/swap-test.ps1` (`tamxos-next`): `swap on 64`, die Datei gegen
  `rm` und `mv` geschützt, `encrypt` abgelehnt, zwei `fill`-Programme
  zusammen über den RAM hinaus mit jeder Seite heil in je vier Runden,
  eine dritte Verbuchung abgelehnt, kein Marker im Klartext im Plattenabbild,
  ein abgeschossener Container startet mit eingeschalteter, leerer
  Auslagerung, dann `swap off` und die Datei gelöscht. Das Volume von
  `tamxos-next` ist kleiner als 16 GiB, darum hat es nur während dieses
  Tests eine Auslagerung.
