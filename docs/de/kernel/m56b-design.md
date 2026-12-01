# M56b – Speicher teilen

ADR 0078 legt die Form fest; diese Seite hält die Einzelheiten. Version
0.39.0.

## Die Teile

| Datei | Was |
| --- | --- |
| `kernel/share.tmxl` | die Tabelle der 256 geteilten Bereiche auf dem ersten Kern: `share_make`, `share_map_at`, `share_unmap_at`, `share_free`, `share_allowed`, `share_find`, `share_id_of`, `share_count`, `share_frames` |
| `kernel/winmap.tmxl` | `WIN_SHARED` (0x200), `win_share_map`, `win_share_unmap`, `win_entry`; `win_unmap_in` gibt für einen geteilten Eintrag keinen Frame zurück |
| `kernel/proc.tmxl` | das Band (`proc_share_lo`, `proc_share_hi`), `Process.share_*`, `proc_share_place`, `proc_share_add`, `proc_share_remove`, `proc_share_release` in `proc_win_free`, `proc_in_share`, `proc_range_read`, die Dienste 48 bis 51, `proc_win_room` |
| `kernel/desktop.tmxl`, `kernel/deskcore.tmxl` | `desktop_program_room` und der Hook `desk_prog_room` |
| `lib/sys.tmxl` | `sys_share_make`, `sys_share_map`, `sys_share_drop`, `sys_win_room`, `SHARE_PRIVATE`, `SHARE_READ`, `SHARE_WRITE` |
| `programs/edit/main.tmxl`, `programs/files/main.tmxl` | Pixel beim Start für den Platz reserviert, das Maximum daraus |
| `boot/stage2.asm`, `boot/uefi.asm`, `kernel/install.tmxl` | Modi bis 4096 × 2400 |
| `docker/run-qemu.sh` | `TAMXOS_SCREEN` und die Einmal-Datei `/data/screen`: `-device VGA,xres,yres,vgamem_mb` |
| `programs/share.tmxl` | das Testprogramm |

## Das Fenster eines Programms

```
base                                                                   base + cap
| Abbild | Heap ... low | frei | Lücke | Band (cap / 4) | Lücke | Thread-Stacks | Stack |
                                     proc_share_lo  proc_share_hi
```

Der Platz des Heaps endet eine Seite unter `proc_share_lo`. Ein geteilter
Bereich nimmt die erste freie Stelle seiner Seiten im Band
(`proc_share_place`); der Eintrag des Programms hält für bis zu 8
Bereiche Offset, Seiten, Tabelleneintrag und ob schreibbar.

## Die Dienste

| Nummer | Dienst | Antwort |
| --- | --- | --- |
| 48 | `share_make(g, bytes, mode)` | die Kennung, die Adresse in `g` gewährt, oder abgelehnt mit dem, was das Programm nehmen darf |
| 49 | `share_map(g, id, writable)` | die Bytes, die Adresse in `g` gewährt, oder abgelehnt mit 0 |
| 50 | `share_drop(at)` | 1, oder fehlgeschlagen, solange der Bereich die Pixel des Fensters hält oder ein anderer Eintrag des Programms beschäftigt ist |
| 51 | `win_room()` | die größten Fensterpixel, Breite << 32 \| Höhe |

Die Frames eines Bereichs kommen aus `pmm` als Frames von Programmen und
werden genullt; die Liste ihrer Adressen nimmt Kernel-Frames. Vorher
prüft das Anlegen Seiten und Liste gegen `proc_mem_avail`. Ids tragen
eine Generation, sodass die Id eines freigegebenen Bereichs nichts mehr
nennt.

Die Bereichsprüfung der Dienste, `proc_range_ok`, nimmt Adressen in
einem geteilten Bereich an, den das Programm beschreibbar mappt;
`proc_range_read`, nur für die Pixel eines Fensters, die allein der
Desktop liest, nimmt auch nur lesend gemappte an.

## Einträge

| Eintrag | Bits |
| --- | --- |
| der des Erzeugers und eine schreibbare Abbildung | Frame, present, write, `WIN_SHARED`, nicht ausführbar |
| eine Abbildung nur zum Lesen | Frame, present, `WIN_SHARED`, nicht ausführbar |

`win_unmap_in` löscht einen geteilten Eintrag und gibt 0 zurück, also
gibt weder `win_drop` noch der Abbau des Fensters den Frame frei;
`share_unmap_at` zählt das Fenster ab und gibt den Bereich mit dem
letzten frei. Die Seitentabellen bleiben bis `paging_release`. Die Uhr
der Auslagerung sieht einen geteilten Eintrag nie, sodass die Seiten
eines geteilten Bereichs nie ausgelagert werden.

## Abgeben

`share_drop` braucht ein ruhiges Programm außer dem Aufrufer
(`proc_share_quiet`): seine Festheftungen bei 1 (das Abgeben selbst) und
kein anderer Eintrag, der läuft, in einer Warteschlange steht, fort ist
oder einem Kern gehört. Nur der erste Kern holt einen Eintrag aus
`SCHED_OWN_KERNEL`, und ein Kern lädt `cr3` vor jedem Programm, das er
nimmt, also hält danach kein TLB die Seiten. `proc_win_free` gibt jeden
Bereich des Fensters ab, nachdem das Programm endete.

## Der Bildschirm

Die Lader führen GOP- und VBE-Modi bis 4096 × 2400 und nehmen den
größten; ab einer Breite von 1600 zeichnet der Kernel im Maßstab 2, also
ist 3840 × 2160 ein Desktop von 1920 × 1080, innerhalb der 64 × 48
Kacheln des Framebuffers. `desktop_program_room` gibt den Bildschirm
weniger einem Pixel an jeder Seite und weniger Statusleiste, Titelleiste
und Rahmen, genau das, was ein Maximieren verlangt.

## Zahlen auf `tamxos-next`

| Was | Wert |
| --- | --- |
| der Bildschirm ohne Einmal-Datei | 2560 × 1600, gezeichnet als 1280 × 800 |
| der Editor dort maximiert | 1278 × 770 |
| der Editor maximiert auf 3840 × 2160 | 1918 × 1050 |
| ein Bereich von 1 MiB, schreibbar und nur lesend abgebildet | jedes Wort in beiden gelesen, die Antwort zurück, das Schreiben in den nur lesenden ein `#PF` |

## Tests

- `kernel/tests/share_test.tmxl`: die genullten Frames eines Bereichs,
  dieselben Frames in zwei Fenstern mit und ohne Schreibrecht, ein
  Abbau eines Fensters, der sie lässt, die letzte Freigabe, die sie
  freigibt, wer abbilden darf, eine neue Kennung für einen wieder
  benutzten Eintrag, ein abgelehnter Bereich, der nichts zurücklässt;
  das Band unter den Stacks, Stellen nacheinander und wieder, und ein
  von zwei Programmen abgebildeter Bereich, der mit der zweiten Freigabe
  geht.
- `kernel/tests/screen_test.tmxl`: `screen` nimmt 3840x2160 und lehnt
  über 4096x2400 ab; `seed/src/asm/tests.rs` lässt den Lader einen
  4K-Modus setzen, und `asm_test.tmxl` hat die neuen Bytes und den Hash.
- `scripts/share-test.ps1` (`tamxos-next`): ein Bereich angelegt, von
  zwei anderen Programmen schreibbar und nur lesend abgebildet, das
  Schreiben in den nur lesenden schlägt fehl, das Abgeben, die Zeile von
  `mem`, ein abgegebener und ein privater Bereich abgelehnt.
- `scripts/edit-test.ps1` (`tamxos-next`) maximiert den Editor und prüft,
  dass er den ganzen Platz nimmt; mit `-Screen 3840x2160` läuft er einmal
  auf einem 4K-Start.
