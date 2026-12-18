# M101 – Ein ruhigerer Desktop (1.23.0)

Keine Shell nach dem ersten Login, Shell-Fenster in der Mitte,
Verknüpfungen, die ohne Shell starten, ein Mauszeiger, der über dem
Fenster eines Programms auf dem Bildschirm bleibt, und Ton, der eine
stockende Hauptschleife übersteht (ADR 0152).

## Dateien

| Datei | Enthält |
| --- | --- |
| `kernel/console.tmxl` | `CONSOLE_QUIET_TICKS`, `console_quiet_until`, das Verwerfen in `console_key` |
| `kernel/desktop.tmxl` | `desk_shell_center` und die Mitte in `desk_place_shell`, `desk_report_opened`, `desk_ptr_band`, `desk_paint_clip` und die Streifen in `desk_paint_rect` und `desktop_program_flush` |
| `kernel/deskcore.tmxl` | `desk_shortcut_start`, `desk_start_proc`, die Reihenfolge in `desk_shortcut_run` |
| `kernel/snd/hda.tmxl` | `floor`, `underruns` und `late` in `HdaCtrl`, das Wachsen in `hda_poll` |
| `kernel/shellsnd.tmxl` | `silence ahead` und `underruns` in der Zeile `timing` |
| `console_test` 19, 44, `desktop_test` 68, 69, `deskcore_test` 11, `hda_test` 5, 6 | die Tests |

## Tasten nach einem lokalen Login

`console_submit` setzt `console_quiet_until` auf die Uhr der Konsole
plus `CONSOLE_QUIET_TICKS` (50, eine halbe Sekunde bei 100 Hz), sobald
der Nutzer drin ist. `console_key` verwirft bis dahin jedes Byte. Eine
Sitzung, die die Konsole ohne Passwort beginnt, wie auf einem Stick,
hat keine Ruhezeit.

## Shell-Fenster

```
desk_place_shell
  Raster: (Bildschirmbreite - 48) / 8 Spalten, (Höhe - 80) / Zeile Zeilen, höchstens 80×24
  x0 = (Bildschirmbreite - Fensterbreite) / 2
  y0 = Leiste + (Bildschirmhöhe - Leiste - Fensterhöhe) / 2
  jedes schon offene Shell-Fenster verschiebt es um einen Kaskadenschritt (24 px) nach rechts unten
  über den Bildschirmrand: zurück auf x0, y0
```

Host-Tests setzen `desk_shell_center` auf false und behalten die Ecke
(16, 32). `desk_open_shell` schreibt `desktop: window opened at X,Y size
CxR` ins Log; `console-test`, `desktop-test` und `usb-test` nehmen als
ihr Fenster das zuletzt bewegte, sonst das zuerst geöffnete, und ziehen
es vor ihren eigenen Bewegungen auf (16, 32).

## Verknüpfungen

```
desk_shortcut_run(k, uid)
  der Befehl der Verknüpfung k
  desk_shortcut_start: "start " <Pfad> [<Argumente>]?
    path_resolve(Home, Pfad); vfs_boot lehnt ab; ein Verzeichnis bekommt /main.tmxl
    proc_name_of benennt es; desk_start_proc(Pfad, Name, uid, admin, Home, Argumente)
    PROC_START_OK ──► fertig, kein Fenster
  sonst ──► desktop_open_shell_for(uid) und der Befehl in seine Shell
```

## Der Mauszeiger

`desk_ptr_band(c, k, out)` schneidet das Rechteck `c` bei `ptr_y` und
`ptr_y + PTR_H`: Streifen 0 darüber, Streifen 1 die Zeilen des Zeigers,
Streifen 2 darunter. `desk_paint_rect` und der Zweig des obersten
Fensters in `desktop_program_flush` zeichnen die drei Streifen
nacheinander, mit `desktop_pointer_hide` und `desktop_pointer_show` nur
um Streifen 1. Liegt der Zeiger auf der Leiste
(`ptr_y < DESKTOP_STATUS_H`), hebt `desk_paint_rect` ihn wie bisher für
das ganze Rechteck ab. Beim Bild von TamX Puck mit 1024×640 Pixeln ist
der Zeiger für 12 statt 640 Zeilen weg.

Seit 1.24.1 wird ein oberstes Fenster, das nur verschoben wird
(`desk_apply` mit gleicher Größe), an seiner neuen Stelle allein
gezeichnet (`desk_paint_top`), und nur die Teile seiner alten Stelle, die
es freigab (`rect_minus`, höchstens vier), werden in Tiefenreihenfolge
neu gemalt. Vorher wurde die Vereinigung beider Stellen vom Hintergrund
an gemalt, sodass ein Shell-Fenster darunter bei jedem Schritt durch das
Fenster von TamX Puck blitzte. `desktop_test` 70 und 71 decken das ab;
`desk_paint_px` zählt, was `desk_paint_clip` malte.

## Die Untergrenze des Tons

```
hda_poll
  played > fill (ein Unterlauf):
    floor = min(HDA_AHEAD, floor + (played - fill) + HDA_CHUNK)
    fill = played; underruns += 1; late = true
  Füllen: solange late und fill - played < floor, zuerst Stille
```

| Strom | Untergrenze |
| --- | --- |
| Start | `HDA_FLOOR`, 4096 Bytes, 21 ms |
| nach einem Unterlauf | gewachsen um den Fehlbetrag und 4096 Bytes |
| höchstens | `HDA_AHEAD`, 57344 Bytes, 300 ms |

`snd` gibt `timing: lowest lead <ms> ms, longest poll gap <ms> ms,
silence ahead <ms> ms, underruns <n>` aus.

Seit 1.24.1 setzt jeder Start den Stream-Deskriptor zurück, sodass die
Position des Links wieder bei 0 beginnt; ein Stopp hatte sie stehen
lassen, und der nächste Start zählte das als Unterlauf und ließ die
Untergrenze auf ihr Größtes wachsen. Die Füllung beendet `late` auch,
bevor sie bei `HDA_AHEAD` aufhört, sodass eine so weit gewachsene
Untergrenze den Ton nicht dauerhaft fernhält. `hda_test` 17 und 18
decken beides ab.

## Tests

- `console_test` 19: ein Enter direkt nach dem Login erreicht den
  Desktop nicht; nach `CONSOLE_QUIET_TICKS` kommen Tasten an. 44 wartet
  die Ruhezeit vor seinen Tasten ab.
- `desktop_test` 68: ohne die Ecke öffnet ein Shell-Fenster in der
  Mitte, so weit es passt kaskadiert, und schreibt seinen Platz ins
  Log. 69: die Streifen um den Zeiger, über, im und unter dem Rechteck.
- `deskcore_test` 11: `start /games/fly fast 2` erreicht den Platzhalter
  für `proc_start` als `games/fly`, `fly` und `fast 2` ohne Fenster; ein
  scheiternder Start und `start -t` öffnen ein Shell-Fenster.
- `hda_test` 5: ein Unterlauf lässt die Untergrenze wachsen und legt ihre
  Stille vor den nächsten Ton. 6: ein neuer Strom beginnt mit der kleinen
  Untergrenze, und der Umlauf des Puffers geht ohne Unterlauf.
- Auf dem Lenovo: keine Shell nach dem ersten Login, TamX Puck von
  seinem Symbol ohne Shell, der Zeiger ruhig über seinem Fenster und die
  Zeitwerte von `snd`, während sein Fenster bewegt wird.
